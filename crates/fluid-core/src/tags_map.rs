//! Wire types of the architectural map, the Analysis result `tags.map` (ADR-0081).
//!
//! The map draws Model entities as nested boxes. The server picks the visible entities from the roots
//! and the expanded keys, lifts every relation to that level and sums its weight, so the client only
//! renders. `TagRef` is the shared shape of a tag on an entity; the project tag service fills it, until
//! then a temporary source derives the crate tag only. TypeScript is generated from these structs.

use serde::{Deserialize, Serialize};

use crate::StructureHeader;

/// How a tag came to be on an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TagOrigin {
    /// Assigned to this very entity.
    Own,
    /// Carried down from a containing entity.
    Inherited,
    /// Assigned by an automatic rule.
    Rule,
    /// Computed by a plugin.
    Provided,
}

/// One tag on one entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagRef {
    /// Stable id of the tag, `<concept>:<name>` (`crate:model-core`).
    pub tag_id: String,
    /// The concept the tag belongs to (`crate`, `layer`, ...).
    pub concept_id: String,
    pub origin: TagOrigin,
}

/// What the map groups by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TagsMapMode {
    /// Entities nested in their containers.
    Containment,
    /// One node per tag; edges aggregate the relations of the members.
    Tag,
}

/// The question: `POST /api/analysis/tags/map`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagsMapRequest {
    /// Entity keys the map starts from. Empty: every workspace crate.
    #[serde(default)]
    pub roots: Vec<String>,
    /// Keys of the containers whose children are shown.
    #[serde(default)]
    pub expanded: Vec<String>,
    pub mode: TagsMapMode,
}

/// A box of the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagsMapNode {
    /// Model entity key; `crate:<name>` for a crate and `tag:<tagId>` for a tag node.
    pub key: String,
    pub name: String,
    /// `crate`, `module`, `struct`, `function`, ... or `tag`.
    pub kind: String,
    /// Key of the containing node when it is drawn too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub parent: Option<String>,
    /// File of the entity, relative to the project root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub file: Option<String>,
    /// Own tags first, then inherited ones.
    pub tags: Vec<TagRef>,
    /// Has children that are not drawn yet.
    pub expandable: bool,
    /// The current diff touches this entity or one inside it.
    pub changed: bool,
    /// Changed entities inside (the entity itself counts when it holds no changed child).
    pub changed_count: u32,
    /// Entities inside, itself included; members of a tag node.
    pub size: u32,
}

/// A relation lifted to the drawn level: `from` and `to` are node keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagsMapEdge {
    pub from: String,
    pub to: String,
    pub weight: u32,
}

/// The map to draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagsMap {
    pub mode: TagsMapMode,
    /// Parents come before their children.
    pub nodes: Vec<TagsMapNode>,
    pub edges: Vec<TagsMapEdge>,
    /// Keys of the roots the map started from, as resolved.
    pub roots: Vec<String>,
    /// Workspace crates (or top-level entities) the current diff touches, for the "changed" seed.
    pub changed_roots: Vec<String>,
    /// Some expansion was left out to keep the map drawable.
    pub capped: bool,
}

/// `POST /api/analysis/tags/map`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagsMapResponse {
    #[serde(flatten)]
    pub header: StructureHeader,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub map: Option<TagsMap>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = include_str!("../../../fixtures/contracts/tags-map.json");

    #[test]
    fn the_shared_fixture_round_trips() {
        let response: TagsMapResponse = serde_json::from_str(MAP).expect("fixture parses");
        let value: serde_json::Value = serde_json::from_str(MAP).expect("json");
        assert_eq!(serde_json::to_value(&response).expect("value"), value);
        let map = response.map.expect("map");
        assert_eq!(map.mode, TagsMapMode::Containment);
        assert!(map.nodes.iter().any(|node| node.expandable));
    }

    #[test]
    fn a_request_defaults_roots_and_expanded() {
        let request: TagsMapRequest = serde_json::from_str(r#"{"mode":"tag"}"#).expect("request");
        assert!(request.roots.is_empty() && request.expanded.is_empty());
        assert_eq!(request.mode, TagsMapMode::Tag);
    }
}
