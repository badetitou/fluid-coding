//! Wire types for `/api/model/*` (ADR-0063 R2).
//!
//! The project's code model is `badetitou/model`'s `Model`, built and analysed in `fluid-index`. This
//! module holds only the pure, serde-shaped answers the server returns, so `fluid-core` stays free of
//! any `model-*` dependency for the code model and keeps compiling to wasm32. TypeScript is generated
//! from these structs.

use serde::{Deserialize, Serialize};

/// Where the Model of the current root stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ModelState {
    Indexing,
    Ready,
    Failed,
}

/// `GET /api/model/status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelStatus {
    pub state: ModelState,
    /// Changes each time the Model is rebuilt with different content; empty until the first build.
    pub generation: String,
    /// Snake_case code of the failure, present only when `state` is `failed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub error_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub error: Option<String>,
    /// Model language ids, sorted.
    pub languages: Vec<String>,
    pub entities: u32,
    pub relations: u32,
    /// Wall-clock milliseconds of the last full build; `0` before the first one finishes.
    pub build_ms: u32,
    /// Milliseconds of the last incremental update; absent until one rebuilt the Model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub update_ms: Option<u32>,
}

/// An entity named by its Model key, enough to open it without a second request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelEntityRef {
    pub key: String,
    pub name: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub file: Option<String>,
}

/// An entity and its fan-in plus fan-out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelDegreeRow {
    pub entity: ModelEntityRef,
    pub incoming: u32,
    pub outgoing: u32,
}

/// Dependency cycles (strongly connected components over calls and references).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelCycles {
    /// Number of cyclic components.
    pub count: u32,
    pub cyclic_entities: u32,
    /// Entities that call or reference themselves and belong to no larger cycle.
    pub self_loop_count: u32,
    /// Largest components first, capped; each lists a capped number of members.
    pub components: Vec<Vec<ModelEntityRef>>,
}

/// Entities with no use at all, candidates for dead code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelUnused {
    pub total: u32,
    /// The first entries up to the cap, in Model order.
    pub items: Vec<ModelEntityRef>,
}

/// `GET /api/model/analysis`, computed once per generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelAnalysis {
    pub generation: String,
    pub entities: u32,
    pub relations: u32,
    pub cycles: ModelCycles,
    pub top_degrees: Vec<ModelDegreeRow>,
    pub unused: ModelUnused,
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = include_str!("../../../fixtures/contracts/model-status.json");
    const ANALYSIS: &str = include_str!("../../../fixtures/contracts/model-analysis.json");

    #[test]
    fn status_fixture_round_trips() {
        let status: ModelStatus = serde_json::from_str(STATUS).expect("status fixture");
        assert_eq!(status.state, ModelState::Ready);
        let value: serde_json::Value = serde_json::from_str(STATUS).expect("json");
        assert_eq!(serde_json::to_value(&status).expect("value"), value);
    }

    #[test]
    fn analysis_fixture_round_trips() {
        let analysis: ModelAnalysis = serde_json::from_str(ANALYSIS).expect("analysis fixture");
        assert_eq!(analysis.cycles.count, 1);
        let value: serde_json::Value = serde_json::from_str(ANALYSIS).expect("json");
        assert_eq!(serde_json::to_value(&analysis).expect("value"), value);
    }
}
