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
    /// Structure itself refused the Model (it holds no language at all); see `problem`.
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
    /// The built-in rules of every language of the Model.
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rules_source: Option<StructureRulesSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub problem: Option<StructureProblem>,
}

/// How thoroughly Structure knows a language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum StructureTier {
    /// Rules written for the language (Rust, Java, TypeScript, Pharo).
    Dedicated,
    /// Model containers as units, module domains, path-based layers.
    Generic,
}

/// One language of the Model and how it was classified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureLanguageReport {
    /// Model language id (`rust`, `typescript`, `python`, ...).
    pub language: String,
    pub tier: StructureTier,
    /// Entities of this language Structure could not place.
    pub skipped: u32,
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
    /// Each language of the Model and how Structure classified it.
    pub languages: Vec<StructureLanguageReport>,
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
    /// The project's show-all setting was on: the graph holds every node and edge, no cap applied.
    pub show_all_nodes: bool,
    /// The cap cut the graph: a list is shorter than its total. Always `false` with `show_all_nodes`.
    pub capped: bool,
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

/// A cell reached by an impact, with the smallest distance of its entities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureImpactedCell {
    pub id: String,
    pub distance: u32,
}

/// Impact of a change set, as Structure's `impact` computes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureImpact {
    /// The ref the change set is measured against; `HEAD` for the working tree.
    pub base: String,
    pub changed_files: u32,
    /// Changed files that only lost lines (deleted or trimmed), sorted. They seed nothing.
    pub deleted_files: Vec<String>,
    /// Placed top-level entities the changed lines stand for (Model keys), sorted.
    pub changed_entities: Vec<String>,
    pub changed_cells: Vec<String>,
    /// Cells holding reached entities and not changed themselves.
    pub impacted_cells: Vec<StructureImpactedCell>,
    /// Entities reached (changed ones excluded), nearest first, capped at 1,000.
    pub reached: Vec<StructureReached>,
    /// Entities reached before the cap; exceeds `reached.len()` when the cap bites.
    pub reached_total: u32,
    /// Changed keys that name no placed entity; data, not an error.
    pub unplaced_keys: Vec<String>,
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
        assert_eq!(
            response.impact.expect("impact").impacted_cells[0].distance,
            1
        );
    }

    #[test]
    fn unsupported_fixture_round_trips() {
        let response: StructureMatrixResponse = round_trip(UNSUPPORTED);
        assert_eq!(response.header.state, StructureState::Unsupported);
        assert_eq!(
            response.header.problem.expect("problem").code,
            "structure_language_unsupported"
        );
        assert!(response.matrix.is_none());
    }
}
