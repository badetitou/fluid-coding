//! Shared fixtures of the tag tests: a small workspace shaped like the Tags mockup.

use super::*;

fn entity(key: &str, kind: TagKind, file: Option<&str>) -> EntityFact {
    let (parent, name) = match key.rsplit_once('/') {
        Some((parent, name)) => (Some(parent.to_string()), name),
        None => (None, key),
    };
    EntityFact {
        key: key.to_string(),
        name: name.to_string(),
        kind,
        file: file.map(str::to_string),
        parent,
    }
}

/// Two crates, `core` with two modules, and one fileless namespace under `cli`.
pub(super) fn facts() -> TagFacts {
    use TagKind::{Crate, Function, Module, Type};
    TagFacts {
        entities: vec![
            entity("core", Crate, Some("crates/core/Cargo.toml")),
            entity("core/graph", Module, Some("crates/core/src/graph.rs")),
            entity("core/graph/Graph", Type, Some("crates/core/src/graph.rs")),
            entity(
                "core/graph/add_edge",
                Function,
                Some("crates/core/src/graph.rs"),
            ),
            entity("core/query", Module, Some("crates/core/src/query.rs")),
            entity(
                "core/query/run_query",
                Function,
                Some("crates/core/src/query.rs"),
            ),
            entity("cli", Crate, Some("crates/cli/Cargo.toml")),
            entity("cli/ns", Module, None),
            entity("cli/ns/main", Function, Some("crates/cli/src/main.rs")),
            entity("cli/find_all", Function, Some("crates/cli/src/lib.rs")),
        ],
        relations: vec![
            RelationFact {
                from: "cli/ns/main".into(),
                to: "core/graph/add_edge".into(),
                calls: true,
            },
            RelationFact {
                from: "cli/find_all".into(),
                to: "core/query/run_query".into(),
                calls: false,
            },
        ],
        members: vec![
            CrateMember::conventional("core"),
            CrateMember::conventional("cli"),
        ],
    }
}

pub(super) fn concept(id: &str, scope: &[TagKind], mode: TagMode) -> TagConcept {
    TagConcept {
        id: id.into(),
        name: id.into(),
        description: String::new(),
        scope: scope.to_vec(),
        mode,
        generator: None,
        source: None,
    }
}

pub(super) fn tag(id: &str, concept: &str, rules: Vec<TagRuleSpec>) -> Tag {
    Tag {
        id: id.into(),
        concept_id: concept.into(),
        name: id.into(),
        color: "domain".into(),
        pattern: 0,
        description: String::new(),
        rules: rules
            .into_iter()
            .enumerate()
            .map(|(i, spec)| TagRule {
                id: format!("{id}-r{i}"),
                enabled: true,
                spec,
            })
            .collect(),
        source: None,
        generated: false,
    }
}

pub(super) fn assign(tag: &str, entity: &str) -> TagAssignment {
    TagAssignment {
        tag_id: tag.into(),
        entity: entity.into(),
    }
}

pub(super) fn origins(resolution: &TagResolution, key: &str) -> Vec<(String, TagOrigin)> {
    resolution
        .tags_of(key)
        .iter()
        .map(|r| (r.tag_id.clone(), r.origin))
        .collect()
}

pub(super) fn resolve(
    defs: &TagDefinitions,
    provided: &[ProvidedSet],
    facts: &TagFacts,
) -> TagResolution {
    resolve_all(&TagInput {
        defs,
        provided,
        facts,
    })
}
