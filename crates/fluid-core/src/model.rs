use crate::role::EntityRole;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A normalized code graph. Adapters translate Model, Structure, SCIP, tree-sitter and git data into
/// these shapes; the rest of the core only sees this model.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CodeGraph {
    #[serde(default)]
    pub entities: Vec<CodeEntity>,
    #[serde(default)]
    pub relations: Vec<CodeRelation>,
}

impl CodeGraph {
    pub fn new(entities: Vec<CodeEntity>, relations: Vec<CodeRelation>) -> Self {
        Self {
            entities,
            relations,
        }
    }

    pub fn entity(&self, key: &str) -> Option<&CodeEntity> {
        self.entities.iter().find(|entity| entity.key == key)
    }

    pub fn entities_in_file(&self, file: &str) -> Vec<&CodeEntity> {
        self.entities
            .iter()
            .filter(|entity| entity.file.as_deref() == Some(file))
            .collect()
    }

    pub fn files(&self) -> HashSet<&str> {
        self.entities
            .iter()
            .filter_map(|entity| entity.file.as_deref())
            .collect()
    }

    pub fn relations_of(&self, key: &str, direction: Direction) -> Vec<&CodeRelation> {
        self.relations
            .iter()
            .filter(|relation| match direction {
                Direction::Incoming => relation.to == key,
                Direction::Outgoing => relation.from == key,
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Incoming,
    Outgoing,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CodeEntity {
    /// Stable across builds when the provider can guarantee it (SCIP, Pharo key, file key).
    pub key: String,
    pub kind: EntityKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<SourceRange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_key: Option<String>,
    #[serde(default)]
    pub external: bool,
    /// Test or build script, computed server-side from the file path. Absent means `source`.
    #[serde(default, skip_serializing_if = "EntityRole::is_source")]
    pub role: EntityRole,
}

impl CodeEntity {
    pub fn local(key: impl Into<String>, kind: EntityKind, name: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            kind,
            name: name.into(),
            language: None,
            file: None,
            range: None,
            parent_key: None,
            external: false,
            role: EntityRole::Source,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, rename = "GraphEntityKind")
)]
pub enum EntityKind {
    Package,
    Namespace,
    Class,
    Interface,
    Trait,
    Method,
    Field,
    File,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceRange {
    pub start_line: u32,
    pub start_column: u32,
    pub end_line: u32,
    pub end_column: u32,
}

impl SourceRange {
    pub const fn new(start_line: u32, start_column: u32, end_line: u32, end_column: u32) -> Self {
        Self {
            start_line,
            start_column,
            end_line,
            end_column,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CodeRelation {
    pub from: String,
    pub to: String,
    pub kind: RelationKind,
    #[serde(default = "default_weight")]
    pub weight: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<RelationProvenance>,
}

fn default_weight() -> u32 {
    1
}

impl CodeRelation {
    pub fn new(from: impl Into<String>, to: impl Into<String>, kind: RelationKind) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            kind,
            weight: 1,
            provenance: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, rename = "GraphRelationKind")
)]
pub enum RelationKind {
    Calls,
    References,
    Inherits,
    Implements,
    Imports,
    Contains,
    Remote,
    Extends,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RelationProvenance {
    Scip,
    TreeSitter,
    Live,
    Manual,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_entities_by_file_and_key() {
        let mut entity = CodeEntity::local("k", EntityKind::Class, "TagStore");
        entity.file = Some("src/tags/TagStore.ts".into());
        let graph = CodeGraph::new(vec![entity], vec![]);

        assert_eq!(graph.entity("k").map(|e| e.name.as_str()), Some("TagStore"));
        assert_eq!(graph.entity("missing"), None);
        assert_eq!(graph.entities_in_file("src/tags/TagStore.ts").len(), 1);
        assert_eq!(graph.files().len(), 1);
    }

    #[test]
    fn round_trips_with_camel_case_fields() {
        let graph = CodeGraph::new(
            vec![CodeEntity::local("k", EntityKind::Class, "TagStore")],
            vec![CodeRelation::new("k", "other", RelationKind::Calls)],
        );
        let json = serde_json::to_string(&graph).expect("serialize");
        assert!(!json.contains("\"parentKey\""));
        let decoded: CodeGraph = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(decoded, graph);
    }

    #[test]
    fn relation_provenance_matches_the_typescript_contract() {
        let values = [
            (RelationProvenance::Scip, "\"scip\""),
            (RelationProvenance::TreeSitter, "\"tree-sitter\""),
            (RelationProvenance::Live, "\"live\""),
            (RelationProvenance::Manual, "\"manual\""),
        ];
        for (provenance, expected) in values {
            assert_eq!(
                serde_json::to_string(&provenance).expect("serialize"),
                expected
            );
            let decoded: RelationProvenance = serde_json::from_str(expected).expect("deserialize");
            assert_eq!(decoded, provenance);
        }
    }
}
