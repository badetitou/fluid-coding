//! Rule evaluation: which entities a rule matches (ADR-0070). A rule only reaches entities whose kind is
//! in the concept's scope.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::{
    TagError, TagErrorCode, TagFacts, TagKind, TagRelation, TagRuleSpec,
    facts::FactIndex,
    pattern::{glob, name_regex},
};

/// The entities a rule matched, as indexes into the facts, and a soft warning.
pub(crate) struct Matched {
    pub(crate) ids: Vec<usize>,
    pub(crate) warning: Option<String>,
}

fn in_scope(ix: &FactIndex<'_>, scope: &[TagKind]) -> Vec<usize> {
    (0..ix.facts.entities.len())
        .filter(|&i| scope.contains(&ix.facts.entities[i].kind))
        .collect()
}

/// The entities a relation target names: the key itself, what it contains, or a whole crate.
fn target_set(ix: &FactIndex<'_>, target: &str) -> (HashSet<usize>, bool) {
    let by_key = ix.by_key.get(target).copied();
    let member = ix.facts.members.iter().any(|m| m.name == target);
    let set = (0..ix.facts.entities.len())
        .filter(|&i| {
            (member && ix.crate_name(i) == Some(target))
                || by_key.is_some_and(|root| ix.chain(i).any(|a| a == root))
        })
        .collect();
    (set, by_key.is_some() || member)
}

fn related(ix: &FactIndex<'_>, relation: TagRelation, target: &str) -> (HashSet<usize>, bool) {
    let (targets, known) = target_set(ix, target);
    let mut hits = HashSet::new();
    for edge in &ix.facts.relations {
        let (Some(&from), Some(&to)) = (
            ix.by_key.get(edge.from.as_str()),
            ix.by_key.get(edge.to.as_str()),
        ) else {
            continue;
        };
        match relation {
            TagRelation::DependsOn if targets.contains(&to) && !targets.contains(&from) => {
                hits.insert(from);
            }
            TagRelation::CalledBy
                if edge.calls && targets.contains(&from) && !targets.contains(&to) =>
            {
                hits.insert(to);
            }
            _ => {}
        }
    }
    (hits, known)
}

pub(crate) fn eval(
    spec: &TagRuleSpec,
    scope: &[TagKind],
    ix: &FactIndex<'_>,
) -> Result<Matched, TagError> {
    let candidates = in_scope(ix, scope);
    let entities = &ix.facts.entities;
    let mut warning = None;
    let ids = match spec {
        TagRuleSpec::Crate { pattern } => {
            let re = glob(pattern)?;
            let names: HashSet<&str> = ix
                .facts
                .members
                .iter()
                .map(|m| m.name.as_str())
                .filter(|name| re.is_match(name))
                .collect();
            if names.is_empty() {
                warning = Some("Matches no workspace member.".to_string());
            }
            // When crates are in scope the crate entity carries the tag and its members inherit it.
            let crate_only = scope.contains(&TagKind::Crate);
            candidates
                .into_iter()
                .filter(|&i| {
                    ix.crate_name(i).is_some_and(|c| names.contains(c))
                        && (!crate_only || entities[i].kind == TagKind::Crate)
                })
                .collect()
        }
        TagRuleSpec::Path { pattern } => {
            let re = glob(pattern)?;
            candidates
                .into_iter()
                .filter(|&i| entities[i].file.as_deref().is_some_and(|f| re.is_match(f)))
                .collect()
        }
        TagRuleSpec::Name { pattern } => {
            let re = name_regex(pattern)?;
            candidates
                .into_iter()
                .filter(|&i| re.is_match(&entities[i].name))
                .collect()
        }
        TagRuleSpec::Kind { kind } => candidates
            .into_iter()
            .filter(|&i| entities[i].kind == *kind)
            .collect(),
        TagRuleSpec::Relation { relation, target } => {
            if target.trim().is_empty() {
                return Err(TagError::new(
                    TagErrorCode::EmptyTarget,
                    "Name a crate or entity",
                ));
            }
            let (hits, known) = related(ix, *relation, target);
            if !known {
                warning = Some("Unknown crate or entity.".to_string());
            }
            candidates
                .into_iter()
                .filter(|i| hits.contains(i))
                .collect()
        }
    };
    Ok(Matched { ids, warning })
}

/// One entity of a preview sample.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PreviewEntity {
    pub key: String,
    pub name: String,
    pub kind: TagKind,
    pub file: Option<String>,
}

/// What a rule would reach: a count, a sample, or why it cannot be evaluated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RulePreview {
    pub count: u32,
    pub sample: Vec<PreviewEntity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<TagError>,
}

/// Evaluates one unsaved rule. An invalid pattern is reported in `error`, never as a panic or a 500.
pub fn preview_rule(
    spec: &TagRuleSpec,
    scope: &[TagKind],
    facts: &TagFacts,
    sample: usize,
) -> RulePreview {
    let ix = FactIndex::new(facts);
    match eval(spec, scope, &ix) {
        Ok(matched) => RulePreview {
            count: u32::try_from(matched.ids.len()).unwrap_or(u32::MAX),
            sample: matched
                .ids
                .iter()
                .take(sample)
                .map(|&i| {
                    let e = &facts.entities[i];
                    PreviewEntity {
                        key: e.key.clone(),
                        name: e.name.clone(),
                        kind: e.kind,
                        file: e.file.clone(),
                    }
                })
                .collect(),
            warning: matched.warning,
            error: None,
        },
        Err(error) => RulePreview {
            count: 0,
            sample: Vec::new(),
            warning: None,
            error: Some(error),
        },
    }
}
