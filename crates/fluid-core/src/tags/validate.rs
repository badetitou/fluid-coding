//! Validation of `.fluid/tags.json` before it is saved (ADR-0070), generated tags and orphans.
//! Saving is blocked while [`validate_definitions`] returns an error.

use std::collections::HashSet;

use super::{
    CrateMember, Tag, TagAssignment, TagConcept, TagDefinitions, TagError, TagErrorCode, TagFacts,
    TagRuleSpec,
    pattern::{glob, name_regex},
};

const PALETTE: [&str; 6] = [
    "domain", "language", "surface", "analysis", "storage", "hotspot",
];

/// A palette name or one of the ten generated hues `h0` to `h9`.
pub fn valid_color(color: &str) -> bool {
    PALETTE.contains(&color)
        || color
            .strip_prefix('h')
            .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
}

/// User ids: lowercase letters, digits, `-` and `_`. `:` and `/` are reserved for provided and
/// generated tags.
pub fn valid_user_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// A valid user id derived from a display name, with a numeric suffix until `taken` no longer uses it.
pub fn unique_id(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    base = base.trim_matches('-').chars().take(48).collect();
    if base.is_empty() {
        base = "tag".into();
    }
    let mut candidate = base.clone();
    let mut n = 2;
    while taken(&candidate) {
        candidate = format!("{base}-{n}");
        n += 1;
    }
    candidate
}

/// The tags a concept's generator makes, one per workspace member, in member order.
pub fn generated_tags(concept: &TagConcept, members: &[CrateMember]) -> Vec<Tag> {
    let Some(generator) = &concept.generator else {
        return Vec::new();
    };
    members
        .iter()
        .enumerate()
        .map(|(i, member)| Tag {
            id: format!("{}:{}", concept.id, member.name),
            concept_id: concept.id.clone(),
            name: generator.template.replace("{crate}", &member.name),
            color: format!("h{}", i % 10),
            pattern: (i % 6) as u8,
            description: format!("Generated for workspace member {}.", member.name),
            rules: Vec::new(),
            source: None,
            generated: true,
        })
        .collect()
}

fn check_spec(spec: &TagRuleSpec) -> Result<(), TagError> {
    match spec {
        TagRuleSpec::Crate { pattern } | TagRuleSpec::Path { pattern } => glob(pattern).map(drop),
        TagRuleSpec::Name { pattern } => name_regex(pattern).map(drop),
        TagRuleSpec::Kind { .. } => Ok(()),
        TagRuleSpec::Relation { target, .. } if target.trim().is_empty() => Err(TagError::new(
            TagErrorCode::EmptyTarget,
            "Name a crate or entity",
        )),
        TagRuleSpec::Relation { .. } => Ok(()),
    }
}

/// Every problem that blocks a save, in file order; empty means the definitions are valid.
pub fn validate_definitions(defs: &TagDefinitions) -> Vec<TagError> {
    let mut errors = Vec::new();
    let mut ids = HashSet::new();
    for concept in &defs.concepts {
        let on = |code, message: &str| TagError::new(code, message).on(&concept.id);
        if !valid_user_id(&concept.id) {
            errors.push(on(
                TagErrorCode::InvalidId,
                "Concept id: lowercase letters, digits, `-`, `_`",
            ));
        } else if !ids.insert(concept.id.as_str()) {
            errors.push(on(TagErrorCode::DuplicateId, "Concept id is used twice"));
        }
        if concept.name.trim().is_empty() {
            errors.push(on(TagErrorCode::EmptyName, "Concept name is required"));
        }
        if concept.scope.is_empty() {
            errors.push(on(
                TagErrorCode::EmptyScope,
                "Pick at least one entity kind",
            ));
        }
        if concept.source.is_some() {
            errors.push(on(
                TagErrorCode::ReadOnly,
                "Plugin concepts are not stored here",
            ));
        }
    }
    let concept_ids: HashSet<&str> = defs.concepts.iter().map(|c| c.id.as_str()).collect();
    let (mut tag_ids, mut rule_ids) = (HashSet::new(), HashSet::new());
    for tag in &defs.tags {
        let on = |code, message: &str| TagError::new(code, message).on(&tag.id);
        if !valid_user_id(&tag.id) {
            errors.push(on(
                TagErrorCode::InvalidId,
                "Tag id: lowercase letters, digits, `-`, `_`",
            ));
        } else if !tag_ids.insert(tag.id.as_str()) {
            errors.push(on(TagErrorCode::DuplicateId, "Tag id is used twice"));
        }
        if !concept_ids.contains(tag.concept_id.as_str()) {
            errors.push(on(
                TagErrorCode::UnknownConcept,
                "The tag's concept does not exist",
            ));
        }
        if tag.name.trim().is_empty() {
            errors.push(on(TagErrorCode::EmptyName, "Tag name is required"));
        }
        if !valid_color(&tag.color) {
            errors.push(on(TagErrorCode::InvalidColor, "Unknown colour"));
        }
        if tag.pattern >= 6 {
            errors.push(on(TagErrorCode::InvalidPattern, "Pattern is 0 to 5"));
        }
        if tag.source.is_some() || tag.generated {
            errors.push(on(
                TagErrorCode::ReadOnly,
                "Provided and generated tags are not stored here",
            ));
        }
        for rule in &tag.rules {
            if !rule_ids.insert(rule.id.as_str()) {
                errors.push(
                    TagError::new(TagErrorCode::DuplicateId, "Rule id is used twice").on(&rule.id),
                );
            }
            if let Err(error) = check_spec(&rule.spec) {
                errors.push(error.on(&rule.id));
            }
        }
    }
    let generated: Vec<&str> = defs
        .concepts
        .iter()
        .filter(|c| c.generator.is_some())
        .map(|c| c.id.as_str())
        .collect();
    let known = |tag: &str| {
        tag_ids.contains(tag)
            || tag
                .split_once(':')
                .is_some_and(|(concept, _)| generated.contains(&concept))
    };
    for assignment in defs.assignments.iter().chain(&defs.exclusions) {
        if !known(&assignment.tag_id) {
            errors.push(
                TagError::new(
                    TagErrorCode::UnknownTag,
                    "Assignment names a tag that does not exist",
                )
                .on(&assignment.tag_id),
            );
        }
    }
    errors
}

/// Manual assignments and exclusions whose entity no longer exists in the Model.
pub fn find_orphans(defs: &TagDefinitions, facts: &TagFacts) -> Vec<TagAssignment> {
    let keys: HashSet<&str> = facts.entities.iter().map(|e| e.key.as_str()).collect();
    defs.assignments
        .iter()
        .chain(&defs.exclusions)
        .filter(|a| !keys.contains(a.entity.as_str()))
        .cloned()
        .collect()
}

/// `defs` without its orphans.
pub fn remove_orphans(defs: &TagDefinitions, facts: &TagFacts) -> TagDefinitions {
    let keys: HashSet<&str> = facts.entities.iter().map(|e| e.key.as_str()).collect();
    let alive = |a: &TagAssignment| keys.contains(a.entity.as_str());
    TagDefinitions {
        assignments: defs
            .assignments
            .iter()
            .filter(|a| alive(a))
            .cloned()
            .collect(),
        exclusions: defs
            .exclusions
            .iter()
            .filter(|a| alive(a))
            .cloned()
            .collect(),
        ..defs.clone()
    }
}
