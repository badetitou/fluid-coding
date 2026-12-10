//! The resolver (ADR-0070): which tags each entity carries, and why. Precedence per concept: manual
//! assignment, then the user's rules in list order, then plugin-provided tags; a tag on a container is
//! inherited by its members unless the member owns one (exclusive concepts) or excludes it.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::{
    ProvidedSet, Tag, TagConcept, TagDefinitions, TagError, TagFacts, TagMode, TagOrigin, TagRef,
    TagRule, TagRuleSpec, facts::FactIndex, generated_tags, rules::eval,
};

/// Everything a resolution reads. The caller keeps ownership; nothing is cached here.
#[derive(Clone, Copy)]
pub struct TagInput<'a> {
    pub defs: &'a TagDefinitions,
    pub provided: &'a [ProvidedSet],
    pub facts: &'a TagFacts,
}

/// An exclusive concept where several tags matched one entity; the first by precedence won.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagConflict {
    pub entity: String,
    pub concept_id: String,
    pub tag_ids: Vec<String>,
}

/// What one rule did: how many entities it matched, or why it could not run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RuleOutcome {
    pub rule_id: String,
    pub matches: u32,
    pub error: Option<TagError>,
    pub warning: Option<String>,
}

/// The tags of every entity, computed once.
#[derive(Debug, Default)]
pub struct TagResolution {
    index: HashMap<String, usize>,
    refs: Vec<Vec<TagRef>>,
    pub conflicts: Vec<TagConflict>,
    pub rules: Vec<RuleOutcome>,
}

impl TagResolution {
    pub fn tags_of(&self, key: &str) -> &[TagRef] {
        self.index
            .get(key)
            .map_or(&[], |&i| self.refs[i].as_slice())
    }

    /// `keys` to their tags; a key the Model does not know has no entry.
    pub fn select(&self, keys: &[String]) -> std::collections::BTreeMap<String, Vec<TagRef>> {
        keys.iter()
            .filter(|key| self.index.contains_key(key.as_str()))
            .map(|key| (key.clone(), self.tags_of(key).to_vec()))
            .collect()
    }

    pub(crate) fn all(&self) -> impl Iterator<Item = (usize, &[TagRef])> {
        self.refs.iter().map(Vec::as_slice).enumerate()
    }
}

/// One concept with its tags (generated, stored, provided) and what each reaches.
struct Plan<'a> {
    concept: &'a TagConcept,
    tags: Vec<Tag>,
    rule_hits: Vec<HashSet<usize>>,
    provided_hits: Vec<HashSet<usize>>,
}

fn plans<'a>(
    input: &TagInput<'a>,
    ix: &FactIndex<'_>,
    outcomes: &mut Vec<RuleOutcome>,
) -> Vec<Plan<'a>> {
    let mut plans = Vec::new();
    for concept in &input.defs.concepts {
        let mut tags = generated_tags(concept, &input.facts.members);
        tags.extend(
            input
                .defs
                .tags
                .iter()
                .filter(|t| t.concept_id == concept.id)
                .cloned(),
        );
        let mut hits = Vec::new();
        for tag in &tags {
            let mut set = HashSet::new();
            let specs: Vec<(Option<&TagRule>, TagRuleSpec)> = if tag.generated {
                let name = tag.id.rsplit(':').next().unwrap_or_default();
                vec![(
                    None,
                    TagRuleSpec::Crate {
                        pattern: name.to_string(),
                    },
                )]
            } else {
                tag.rules
                    .iter()
                    .map(|r| (Some(r), r.spec.clone()))
                    .collect()
            };
            for (rule, spec) in specs {
                let result = eval(&spec, &concept.scope, ix);
                if let Some(rule) = rule {
                    outcomes.push(match &result {
                        Ok(m) => RuleOutcome {
                            rule_id: rule.id.clone(),
                            matches: u32::try_from(m.ids.len()).unwrap_or(u32::MAX),
                            error: None,
                            warning: m.warning.clone(),
                        },
                        Err(e) => RuleOutcome {
                            rule_id: rule.id.clone(),
                            matches: 0,
                            error: Some(e.clone()),
                            warning: None,
                        },
                    });
                }
                if let (Ok(m), true) = (result, rule.is_none_or(|r| r.enabled)) {
                    set.extend(m.ids);
                }
            }
            hits.push(set);
        }
        let provided_hits = vec![HashSet::new(); tags.len()];
        plans.push(Plan {
            concept,
            tags,
            rule_hits: hits,
            provided_hits,
        });
    }
    for set in input
        .provided
        .iter()
        .filter(|s| input.defs.provider_enabled(&s.provider))
    {
        for concept in &set.concepts {
            let tags: Vec<Tag> = set
                .tags
                .iter()
                .filter(|t| t.concept_id == concept.id)
                .cloned()
                .collect();
            let provided_hits = tags
                .iter()
                .map(|tag| {
                    let keys = set.entities.get(&tag.id).into_iter().flatten();
                    keys.filter_map(|k| ix.by_key.get(k.as_str()).copied())
                        .filter(|&i| concept.scope.contains(&ix.facts.entities[i].kind))
                        .collect()
                })
                .collect();
            let rule_hits = vec![HashSet::new(); tags.len()];
            plans.push(Plan {
                concept,
                tags,
                rule_hits,
                provided_hits,
            });
        }
    }
    plans
}

type Own = Vec<(usize, TagOrigin)>;

/// Tags an entity owns in one concept: manual, then rules, then provided.
fn own_tags(
    plan: &Plan<'_>,
    entity: usize,
    manual: &[usize],
    excluded: &HashSet<usize>,
) -> (Own, Vec<usize>) {
    let allowed = |t: &usize| !excluded.contains(t);
    let by_rule: Vec<usize> = (0..plan.tags.len())
        .filter(|t| plan.rule_hits[*t].contains(&entity))
        .filter(allowed)
        .collect();
    let by_plugin: Vec<usize> = (0..plan.tags.len())
        .filter(|t| plan.provided_hits[*t].contains(&entity))
        .filter(allowed)
        .collect();
    let manual: Vec<usize> = manual.iter().copied().filter(allowed).collect();
    let tiers = [
        (manual.clone(), TagOrigin::Own),
        (by_rule.clone(), TagOrigin::Rule),
        (by_plugin.clone(), TagOrigin::Provided),
    ];
    let mut own: Own = Vec::new();
    for (tags, origin) in tiers {
        for tag in tags {
            if !own.iter().any(|(t, _)| *t == tag) {
                own.push((tag, origin));
            }
        }
    }
    let matched: Vec<usize> = if manual.is_empty() {
        [by_rule, by_plugin].concat()
    } else {
        Vec::new()
    };
    if plan.concept.mode == TagMode::Exclusive {
        own.truncate(1);
    }
    (own, matched)
}

/// Computes every entity's tags.
pub fn resolve_all(input: &TagInput<'_>) -> TagResolution {
    let ix = FactIndex::new(input.facts);
    let mut resolution = TagResolution {
        index: ix
            .by_key
            .iter()
            .map(|(k, v)| ((*k).to_string(), *v))
            .collect(),
        refs: vec![Vec::new(); input.facts.entities.len()],
        ..TagResolution::default()
    };
    let plans = plans(input, &ix, &mut resolution.rules);
    let mut order: Vec<usize> = (0..input.facts.entities.len()).collect();
    order.sort_by_key(|&i| ix.chain(i).count());
    for plan in &plans {
        let tag_index: HashMap<&str, usize> = plan
            .tags
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id.as_str(), i))
            .collect();
        let mut manual: HashMap<usize, Vec<usize>> = HashMap::new();
        for a in &input.defs.assignments {
            if let (Some(&e), Some(&t)) = (
                ix.by_key.get(a.entity.as_str()),
                tag_index.get(a.tag_id.as_str()),
            ) {
                manual.entry(e).or_default().push(t);
            }
        }
        let mut excluded: HashMap<usize, HashSet<usize>> = HashMap::new();
        for a in &input.defs.exclusions {
            if let (Some(&e), Some(&t)) = (
                ix.by_key.get(a.entity.as_str()),
                tag_index.get(a.tag_id.as_str()),
            ) {
                excluded.entry(e).or_default().insert(t);
            }
        }
        let none = HashSet::new();
        let mut carried: Vec<Vec<usize>> = vec![Vec::new(); order.len()];
        for &e in &order {
            let from_parent = ix.parent[e].map_or(Vec::new(), |p| carried[p].clone());
            let entity = &input.facts.entities[e];
            if !plan.concept.scope.contains(&entity.kind) {
                carried[e] = from_parent;
                continue;
            }
            let cut = excluded.get(&e).unwrap_or(&none);
            let (own, matched) = own_tags(plan, e, manual.get(&e).map_or(&[], Vec::as_slice), cut);
            if plan.concept.mode == TagMode::Exclusive && matched.len() > 1 {
                resolution.conflicts.push(TagConflict {
                    entity: entity.key.clone(),
                    concept_id: plan.concept.id.clone(),
                    tag_ids: matched.iter().map(|t| plan.tags[*t].id.clone()).collect(),
                });
            }
            let keep_inherited = !(plan.concept.mode == TagMode::Exclusive && !own.is_empty());
            let inherited: Vec<usize> = if keep_inherited {
                from_parent
                    .into_iter()
                    .filter(|t| !cut.contains(t) && !own.iter().any(|(o, _)| o == t))
                    .collect()
            } else {
                Vec::new()
            };
            let refs = &mut resolution.refs[e];
            let tag_ref = |t: usize, origin| TagRef {
                tag_id: plan.tags[t].id.clone(),
                concept_id: plan.concept.id.clone(),
                origin,
            };
            refs.extend(own.iter().map(|&(t, origin)| tag_ref(t, origin)));
            refs.extend(inherited.iter().map(|&t| tag_ref(t, TagOrigin::Inherited)));
            carried[e] = own.iter().map(|(t, _)| *t).chain(inherited).collect();
        }
    }
    resolution
}
