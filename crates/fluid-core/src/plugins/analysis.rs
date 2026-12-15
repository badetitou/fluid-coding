//! The Analysis port (ADR-0064 R4e): a plugin reads the project's Model (and a change set) and
//! returns typed results. The trait names the results a plugin offers; the Model, the cache and all
//! I/O stay behind the implementation in an upper layer, so this module is pure and wasm32-clean and
//! depends on neither `model-*` nor `structure-model`. A result is one of the existing wire types.

use std::{fmt, future::Future, pin::Pin};

use serde::{Deserialize, Serialize};

use crate::{
    InspectFuture, InspectSectionAnswer, InspectSectionRequest, ModelAnalysis, ModelState,
    ModelStatus, PluginManifest, ReviewState, StructureGraphResponse, StructureImpactResponse,
    StructureMatrixResponse, StructureState, TagsMapResponse,
};

/// Result names the built-in analyses offer. A name is `<analysis id>.<result>`.
pub mod analysis_result {
    pub const MODEL_STATUS: &str = "model.status";
    pub const MODEL_ANALYSIS: &str = "model.analysis";
    pub const STRUCTURE_MATRIX: &str = "structure.matrix";
    pub const STRUCTURE_GRAPH: &str = "structure.graph";
    pub const STRUCTURE_IMPACT: &str = "structure.impact";
    pub const TAGS_MAP: &str = "tags.map";
    pub const AI_REVIEW_FINDINGS: &str = "ai-review.findings";
    /// Refactoring-aware review annotations (ADR-0086), the `annotations` shape.
    pub const REFACTORINGS_ANNOTATIONS: &str = "refactorings.annotations";
}

/// Where a result stands. Every analysis reports the first four; `idle` and `running` are only
/// those of an on-demand analysis (see [`AnalysisPort::on_demand`]): it runs when the reviewer asks.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AnalysisState {
    Indexing,
    Ready,
    Unsupported,
    Failed,
    /// An on-demand analysis that has not run for this change; `data` is an [`OnDemandIdle`].
    Idle,
    /// An on-demand analysis that is running now; `data` is an [`OnDemandIdle`].
    Running,
}

/// The `data` of an `idle` or `running` result: what the reviewer needs to know before asking.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OnDemandIdle {
    /// The agent the run would use, by name; `None` when none can run.
    pub agent: Option<String>,
    /// What running sends, and where, in one sentence the tab shows before the click.
    pub notice: String,
    /// The bounds of a run, in display order.
    pub limits: Vec<OnDemandLimit>,
}

/// One bound of an on-demand run, as the tab shows it ("Files", "30").
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OnDemandLimit {
    pub label: String,
    pub value: String,
}

/// One question to an analysis: the result wanted, and the change set it is measured against
/// (`None`: the working tree against `HEAD`). `review_state` is the reviewer's progress on that change,
/// read-only and absent without a review target (ADR-0066).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisRequest {
    pub result: String,
    pub base: Option<String>,
    pub review_state: Option<ReviewState>,
    /// The body of a `POST`, for a result that takes parameters (`tags.map`); `None` for a `GET`.
    pub params: Option<serde_json::Value>,
}

impl AnalysisRequest {
    pub fn new(result: &str) -> Self {
        Self {
            result: result.to_string(),
            base: None,
            review_state: None,
            params: None,
        }
    }

    /// Attaches the parameters of the question.
    pub fn with_params(mut self, params: Option<serde_json::Value>) -> Self {
        self.params = params;
        self
    }

    /// Attaches the review state; `None` means no review.
    pub fn with_review(mut self, review_state: Option<ReviewState>) -> Self {
        self.review_state = review_state;
        self
    }

    /// What an answer may be cached under: the result, the base and the review `revision`, so a new
    /// mark never serves an answer computed before it (ADR-0066).
    pub fn cache_key(&self) -> String {
        format!(
            "{}\0{}\0{}\0{}",
            self.result,
            self.base.as_deref().unwrap_or(""),
            self.review_state
                .as_ref()
                .map_or(String::new(), |review| review.revision.to_string()),
            self.params
                .as_ref()
                .map_or(String::new(), serde_json::Value::to_string)
        )
    }

    pub fn against(mut self, base: Option<String>) -> Self {
        self.base = base;
        self
    }
}

/// What a process plugin returns (ADR-0064 R4g): a state and data the kernel does not interpret.
/// This is also its wire shape: `{ "state": "ready", "data": ... }`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PluginResult {
    pub state: AnalysisState,
    #[serde(default)]
    pub data: serde_json::Value,
}

/// A result, serialized exactly as its wire type (the variant name is not on the wire).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(untagged)]
pub enum AnalysisOutput {
    /// The answer of an installed process plugin.
    Plugin(Box<PluginResult>),
    ModelStatus(Box<ModelStatus>),
    ModelAnalysis(Box<ModelAnalysis>),
    StructureMatrix(Box<StructureMatrixResponse>),
    StructureGraph(Box<StructureGraphResponse>),
    StructureImpact(Box<StructureImpactResponse>),
    TagsMap(Box<TagsMapResponse>),
}

impl AnalysisOutput {
    /// The state the result carries. A `model.analysis` is only produced when the Model is ready.
    pub fn state(&self) -> AnalysisState {
        let structure = |state: StructureState| match state {
            StructureState::Indexing => AnalysisState::Indexing,
            StructureState::Ready => AnalysisState::Ready,
            StructureState::Unsupported => AnalysisState::Unsupported,
            StructureState::Failed => AnalysisState::Failed,
        };
        match self {
            Self::Plugin(result) => result.state,
            Self::ModelStatus(status) => match status.state {
                ModelState::Indexing => AnalysisState::Indexing,
                ModelState::Ready => AnalysisState::Ready,
                ModelState::Failed => AnalysisState::Failed,
            },
            Self::ModelAnalysis(_) => AnalysisState::Ready,
            Self::StructureMatrix(response) => structure(response.header.state),
            Self::StructureGraph(response) => structure(response.header.state),
            Self::StructureImpact(response) => structure(response.header.state),
            Self::TagsMap(response) => structure(response.header.state),
        }
    }
}

/// Why an analysis could not answer. Distinct from a `failed` state: that is a result, this is a
/// refusal of the question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisError {
    /// The plugin offers no such result.
    UnknownResult { plugin: String, result: String },
    /// The plugin does not offer this operation (for example `refresh`).
    Unsupported { plugin: String, operation: String },
    /// The question's parameters are not valid for this result.
    InvalidRequest { message: String },
    /// The Model is not ready for this question yet.
    NotReady { message: String },
    /// The Model failed, so the question has no answer.
    Unavailable { code: &'static str, message: String },
    /// An on-demand analysis is already running for this project.
    Busy { message: String },
    /// The analysis stopped.
    Internal {
        code: Option<&'static str>,
        message: String,
    },
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownResult { plugin, result } => {
                write!(f, "analysis `{plugin}` offers no result `{result}`")
            }
            Self::Unsupported { plugin, operation } => {
                write!(f, "analysis `{plugin}` does not offer `{operation}`")
            }
            Self::InvalidRequest { message }
            | Self::NotReady { message }
            | Self::Busy { message }
            | Self::Internal { message, .. } => f.write_str(message),
            Self::Unavailable { message, .. } => f.write_str(message),
        }
    }
}

impl std::error::Error for AnalysisError {}

/// The boxed future every analysis operation returns: `dyn AnalysisPort` stays usable without
/// `async-trait`, and the core stays free of any async runtime.
pub type AnalysisFuture<'a> =
    Pin<Box<dyn Future<Output = Result<AnalysisOutput, AnalysisError>> + Send + 'a>>;

/// The boxed future of `AnalysisPort::cancel`: whether a run was stopped.
pub type CancelFuture<'a> = Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

/// An analysis plugin. `manifest().id` is the analysis id a View binds to.
pub trait AnalysisPort: Send + Sync {
    fn manifest(&self) -> PluginManifest;

    /// The results the plugin offers, as `<id>.<result>` names.
    fn results(&self) -> Vec<String>;

    /// Answers one result. A Model that is still indexing or failed is a typed state, not an error.
    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a>;

    /// Whether the analysis runs only when the reviewer asks. `run` then answers from what was computed
    /// (or `idle`), never starts work; `start` does the work.
    fn on_demand(&self) -> bool {
        false
    }

    /// Starts an on-demand analysis and answers when it ends. Only the reviewer's explicit request
    /// reaches it; the default refuses, since an ordinary analysis has nothing to start.
    fn start<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        let error = AnalysisError::Unsupported {
            plugin: self.manifest().id,
            operation: format!("start {}", request.result),
        };
        Box::pin(async move { Err(error) })
    }

    /// Stops the run of an on-demand analysis for the project that is active now (never another
    /// project's); `false` when none was running.
    fn cancel(&self) -> CancelFuture<'_> {
        Box::pin(async { false })
    }

    /// One entity section the manifest's `inspect` field declares (ADR-0067). The default refuses.
    fn inspect_section<'a>(&'a self, request: InspectSectionRequest) -> InspectFuture<'a> {
        let message = format!("section `{}` is not offered", request.section);
        let answer = InspectSectionAnswer::unsupported("inspect_unsupported", message);
        Box::pin(async move { answer })
    }

    /// Brings the plugin's view of the checkout up to date; a new generation only when it changed.
    fn refresh(&self) -> AnalysisFuture<'_> {
        let error = AnalysisError::Unsupported {
            plugin: self.manifest().id,
            operation: "refresh".into(),
        };
        Box::pin(async move { Err(error) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_key_changes_with_the_review_revision() {
        let state = |revision| ReviewState {
            revision,
            totals: crate::ReviewTotals::default(),
            files: vec![],
        };
        let key = |review| AnalysisRequest::new("a.b").with_review(review).cache_key();
        assert_ne!(key(None), key(Some(state(0))));
        assert_ne!(key(Some(state(1))), key(Some(state(2))));
        assert_eq!(key(Some(state(2))), key(Some(state(2))));
    }

    #[test]
    fn a_plugin_result_without_data_reads_as_null() {
        let result: PluginResult =
            serde_json::from_str(r#"{"state":"indexing"}"#).expect("data is optional");
        assert_eq!(result.state, AnalysisState::Indexing);
        assert!(result.data.is_null());
    }

    #[test]
    fn a_failed_result_keeps_its_code_and_message() {
        let result: PluginResult = serde_json::from_str(
            r#"{"state":"failed","data":{"code":"no_project","message":"none"}}"#,
        )
        .expect("failed shape");
        assert_eq!(result.state, AnalysisState::Failed);
        assert_eq!(result.data["code"], "no_project");
    }

    /// The display shapes (`metrics`, `table`) are the web's business: the kernel carries `data` as
    /// the plugin wrote it, whatever its shape, so a renderer can fall back on any of it.
    #[test]
    fn display_shapes_pass_through_the_kernel_unchanged() {
        let text = include_str!("../../../../fixtures/contracts/plugin-result-views.json");
        let fixture: serde_json::Value = serde_json::from_str(text).expect("fixture json");
        let cases = fixture["cases"].as_array().expect("cases");
        assert!(cases.len() >= 10);
        for case in cases {
            let wire = serde_json::json!({ "state": "ready", "data": case["data"] });
            let result: PluginResult = serde_json::from_value(wire.clone()).expect("result");
            let served =
                serde_json::to_value(AnalysisOutput::Plugin(Box::new(result))).expect("served");
            assert_eq!(served, wire, "{}", case["name"]);
        }
    }
}
