//! The numbers the Tags page shows beside the editor (ADR-0070): per-tag counts, conflicts, entities no
//! tag reaches, what each rule matched and the orphans. Computed from one [`TagResolution`].

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::{
    RuleOutcome, TagAssignment, TagConflict, TagInput, TagOrigin, TagResolution, find_orphans,
    generated_tags,
};

/// How many entities carry one tag, and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagCount {
    pub tag_id: String,
    pub carriers: u32,
    /// Carriers that own the tag (manual, rule or provided).
    pub own: u32,
    pub inherited: u32,
    pub manual: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConceptReport {
    pub concept_id: String,
    /// Entities whose kind is in the concept's scope.
    pub in_scope: u32,
    pub tags: Vec<TagCount>,
    pub conflicts: Vec<TagConflict>,
    /// In-scope entities no tag of the concept reaches.
    pub unmatched: u32,
    pub unmatched_sample: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagReport {
    pub concepts: Vec<ConceptReport>,
    pub rules: Vec<RuleOutcome>,
    /// Manual assignments and exclusions on entities that no longer exist.
    pub orphans: Vec<TagAssignment>,
}

/// Entities listed per concept as "matched by no tag".
pub const UNMATCHED_SAMPLE: usize = 5;
/// Conflicts listed per concept; `unmatched` and the counts always cover everything.
pub const CONFLICT_SAMPLE: usize = 20;

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

pub fn build_report(input: &TagInput<'_>, resolution: &TagResolution) -> TagReport {
    let entities = &input.facts.entities;
    let mut counts: HashMap<&str, [usize; 4]> = HashMap::new();
    let mut reached: HashMap<&str, HashSet<usize>> = HashMap::new();
    for (entity, refs) in resolution.all() {
        for r in refs {
            let c = counts.entry(r.tag_id.as_str()).or_default();
            c[0] += 1;
            match r.origin {
                TagOrigin::Inherited => c[2] += 1,
                TagOrigin::Own => {
                    c[1] += 1;
                    c[3] += 1;
                }
                _ => c[1] += 1,
            }
            reached
                .entry(r.concept_id.as_str())
                .or_default()
                .insert(entity);
        }
    }
    let mut concepts = Vec::new();
    let user = input.defs.concepts.iter().map(|c| (c, None));
    let provided = input
        .provided
        .iter()
        .filter(|s| input.defs.provider_enabled(&s.provider))
        .flat_map(|s| s.concepts.iter().map(move |c| (c, Some(s))));
    for (concept, set) in user.chain(provided) {
        let mut tags = generated_tags(concept, &input.facts.members);
        match set {
            Some(set) => tags.extend(
                set.tags
                    .iter()
                    .filter(|t| t.concept_id == concept.id)
                    .cloned(),
            ),
            None => tags.extend(
                input
                    .defs
                    .tags
                    .iter()
                    .filter(|t| t.concept_id == concept.id)
                    .cloned(),
            ),
        }
        let in_scope: Vec<usize> = (0..entities.len())
            .filter(|&i| concept.scope.contains(&entities[i].kind))
            .collect();
        let hit = reached.get(concept.id.as_str());
        let missing: Vec<usize> = in_scope
            .iter()
            .copied()
            .filter(|i| !hit.is_some_and(|h| h.contains(i)))
            .collect();
        concepts.push(ConceptReport {
            concept_id: concept.id.clone(),
            in_scope: count(in_scope.len()),
            tags: tags
                .iter()
                .map(|t| {
                    let c = counts.get(t.id.as_str()).copied().unwrap_or_default();
                    TagCount {
                        tag_id: t.id.clone(),
                        carriers: count(c[0]),
                        own: count(c[1]),
                        inherited: count(c[2]),
                        manual: count(c[3]),
                    }
                })
                .collect(),
            conflicts: resolution
                .conflicts
                .iter()
                .filter(|c| c.concept_id == concept.id)
                .take(CONFLICT_SAMPLE)
                .cloned()
                .collect(),
            unmatched: count(missing.len()),
            unmatched_sample: missing
                .iter()
                .take(UNMATCHED_SAMPLE)
                .map(|&i| entities[i].key.clone())
                .collect(),
        });
    }
    TagReport {
        concepts,
        rules: resolution.rules.clone(),
        orphans: find_orphans(input.defs, input.facts),
    }
}
