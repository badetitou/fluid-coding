//! Wire types for `/api/structure/*` (ADR-0063 R3).
//!
//! Structure runs as a library over the project's `Model` (`fluid-index::structure_*`). These structs
//! mirror the parts of its output the UI reads, so `fluid-core` depends on neither `structure-model`
//! nor any `model-*` crate and keeps compiling to wasm32. Cells and nodes carry Model entity keys,
//! so a membership list joins the Model without a second classifier. TypeScript is generated from
//! these structs.

use serde::{Deserialize, Serialize};

/// Where the Structure analysis of the current Model stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum StructureState {
    /// The Model is still being built; ask again.
    Indexing,
    Ready,
    /// The Model holds a language Structure cannot classify; see `problem`.
    Unsupported,
    /// The Model failed, the rules are invalid, or the analysis failed; see `problem`.
    Failed,
}

/// A typed refusal: a stable snake_case `code` plus a message for humans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureProblem {
    pub code: String,
    pub message: String,
}

/// Where the classification rules came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum StructureRulesSource {
    /// `.structure/rules.toml` of the analysed root.
    File,
    /// The built-in rules of the language.
    Builtin,
}

/// What every `/api/structure/*` answer starts with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureHeader {
    pub state: StructureState,
    /// The Model generation this answer was computed from; empty before the first build.
    pub generation: String,
    /// Languages of the Model, sorted.
    pub model_languages: Vec<String>,
    /// The Structure language used (`java`, `typescript`, `pharo`), when the analysis ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub analysed_language: Option<String>,
    /// Model languages Structure cannot classify. Non-empty only with state `unsupported`: the
    /// Model cannot be filtered per language without a second build, so the whole analysis is
    /// refused rather than misclassifying those entities.
    pub skipped_languages: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rules_source: Option<StructureRulesSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub problem: Option<StructureProblem>,
}

/// A row of the matrix, top to bottom by `order`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureLayer {
    pub id: String,
    pub label: String,
    pub order: u32,
}

/// One `layer x domain` cell with the Model keys of its top-level entities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureCell {
    /// `layer:domain`.
    pub id: String,
    pub layer: String,
    pub domain: String,
    pub size: u32,
    /// Model entity keys, sorted. A method or field belongs to the cell of its owner type.
    pub members: Vec<String>,
}

/// Weighted edges from one cell; `from` and `to` index `cells`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureEdgeGroup {
    pub from: u32,
    pub targets: Vec<StructureEdgeTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureEdgeTarget {
    pub to: u32,
    pub weight: u32,
}

/// Relations between two cells for one relation kind (`call`, `uses`, `extends`, `implements`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureKindEdge {
    pub from: u32,
    pub to: u32,
    pub kind: String,
    pub weight: u32,
}

/// The layer x domain matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureMatrix {
    pub layers: Vec<StructureLayer>,
    pub domains: Vec<String>,
    pub cells: Vec<StructureCell>,
    pub edges: Vec<StructureEdgeGroup>,
    pub kind_edges: Vec<StructureKindEdge>,
    /// Classified top-level entities.
    pub placed: u32,
}

/// `GET /api/structure/matrix`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureMatrixResponse {
    #[serde(flatten)]
    pub header: StructureHeader,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub matrix: Option<StructureMatrix>,
}

/// A placed top-level entity of the graph view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureNode {
    /// Model entity key.
    pub key: String,
    pub name: String,
    /// `class`, `interface`, `enum` or `function`.
    pub kind: String,
    /// Id of its matrix cell.
    pub cell: String,
    pub file: String,
    /// 1-based line of the declaration.
    pub line: u32,
}

/// A relation between two nodes, aggregated per kind; `from` and `to` are node keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureEdge {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub weight: u32,
}

/// The symbol graph of the classified entities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureGraph {
    pub nodes: Vec<StructureNode>,
    pub edges: Vec<StructureEdge>,
    /// Counts before the node and edge caps; larger than the lists when truncated.
    pub total_nodes: u32,
    pub total_edges: u32,
}

/// `GET /api/structure/graph`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureGraphResponse {
    #[serde(flatten)]
    pub header: StructureHeader,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub graph: Option<StructureGraph>,
}

/// A top-level entity a change can reach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureReached {
    pub key: String,
    pub name: String,
    pub cell: String,
    /// Relation hops from the nearest changed entity.
    pub distance: u32,
}

/// How a change set lands on one cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureImpactCell {
    pub cell: String,
    /// Changed entities in the cell.
    pub changed: u32,
    /// Entities of the cell reached by propagation (changed ones excluded).
    pub reached: u32,
    /// Smallest distance of a reached entity; `0` when only changed entities are in the cell.
    pub min_distance: u32,
}

/// Impact of a change set: which entities changed, and which cells and entities they reach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureImpact {
    /// The ref the change set is measured against; `HEAD` for the working tree.
    pub base: String,
    pub changed_files: u32,
    /// Model keys of the changed top-level entities.
    pub changed: Vec<String>,
    pub reached: Vec<StructureReached>,
    pub cells: Vec<StructureImpactCell>,
}

/// `GET /api/structure/impact`. Without a change set `impact` is present and empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureImpactResponse {
    #[serde(flatten)]
    pub header: StructureHeader,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub impact: Option<StructureImpact>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATRIX: &str = include_str!("../../../fixtures/contracts/structure-matrix.json");
    const GRAPH: &str = include_str!("../../../fixtures/contracts/structure-graph.json");
    const IMPACT: &str = include_str!("../../../fixtures/contracts/structure-impact.json");
    const UNSUPPORTED: &str =
        include_str!("../../../fixtures/contracts/structure-unsupported.json");

    fn round_trip<T: Serialize + for<'de> Deserialize<'de>>(raw: &str) -> T {
        let parsed: T = serde_json::from_str(raw).expect("fixture parses");
        let value: serde_json::Value = serde_json::from_str(raw).expect("json");
        assert_eq!(serde_json::to_value(&parsed).expect("value"), value);
        parsed
    }

    #[test]
    fn matrix_fixture_round_trips() {
        let response: StructureMatrixResponse = round_trip(MATRIX);
        assert_eq!(response.header.state, StructureState::Ready);
        let matrix = response.matrix.expect("matrix");
        assert_eq!(matrix.cells[0].members.len(), 2);
    }

    #[test]
    fn graph_fixture_round_trips() {
        let response: StructureGraphResponse = round_trip(GRAPH);
        assert_eq!(response.graph.expect("graph").edges.len(), 1);
    }

    #[test]
    fn impact_fixture_round_trips() {
        let response: StructureImpactResponse = round_trip(IMPACT);
        assert_eq!(response.impact.expect("impact").cells[1].reached, 1);
    }

    #[test]
    fn unsupported_fixture_round_trips() {
        let response: StructureMatrixResponse = round_trip(UNSUPPORTED);
        assert_eq!(response.header.state, StructureState::Unsupported);
        assert_eq!(response.header.skipped_languages, ["rust"]);
        assert!(response.matrix.is_none());
    }
}
