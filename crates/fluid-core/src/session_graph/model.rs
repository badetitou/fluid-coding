//! Wire types for session analysis. Rust owns these shapes; TypeScript mirrors them by hand and the
//! shared JSON fixture is the drift alarm.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsage {
    /// `gen_ai.usage.input_tokens`: includes cached input (ADR-0085).
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    /// `gen_ai.usage.cache_creation.input_tokens`; zero when the provider does not report it.
    #[serde(default)]
    pub cache_write: u64,
    /// `gen_ai.usage.reasoning.output_tokens`; zero when the provider does not report it.
    #[serde(default)]
    pub reasoning_output: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpanAttribute {
    pub key: String,
    pub value: String,
}

/// One span. The `gen_ai.*` fields after `attributes` are optional and default when absent, so a
/// trace stored before they existed still reads (ADR-0085).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TraceSpan {
    pub span_id: String,
    pub parent_span_id: Option<String>,
    pub trace_id: String,
    pub conversation_id: Option<String>,
    pub session_id: Option<String>,
    pub operation: String,
    pub name: String,
    pub agent_name: Option<String>,
    pub provider_name: Option<String>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub duration_ms: u64,
    pub tokens: Option<TokenUsage>,
    pub error_type: Option<String>,
    pub tool_name: Option<String>,
    pub tool_call_id: Option<String>,
    pub content_ref: Option<String>,
    pub attributes: Vec<SpanAttribute>,
    /// `gen_ai.agent.id`.
    #[serde(default)]
    pub agent_id: Option<String>,
    /// `gen_ai.agent.version`.
    #[serde(default)]
    pub agent_version: Option<String>,
    /// `gen_ai.agent.description`.
    #[serde(default)]
    pub agent_description: Option<String>,
    /// `gen_ai.request.model`.
    #[serde(default)]
    pub request_model: Option<String>,
    /// `gen_ai.response.model`.
    #[serde(default)]
    pub response_model: Option<String>,
    /// `gen_ai.response.finish_reasons`.
    #[serde(default)]
    pub finish_reasons: Vec<String>,
    /// `gen_ai.tool.type`.
    #[serde(default)]
    pub tool_type: Option<String>,
    /// `gen_ai.skill.name`.
    #[serde(default)]
    pub skill_name: Option<String>,
    /// `gen_ai.skill.source.uri`.
    #[serde(default)]
    pub skill_source_uri: Option<String>,
    /// `fluid.cost.usd`, kept as a typed field (the currency comes from the price table). Derived
    /// when a trace is served, never stored: ingestion leaves it empty (ADR-0085). Absent means no
    /// price or no usage, never zero. See [`TraceSpan::with_cost`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<crate::Cost>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TraceSession {
    pub id: String,
    pub title: String,
    pub agent: String,
    pub provider: String,
    pub conversation_id: Option<String>,
    pub start_ms: i64,
    pub end_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionTrace {
    pub sessions: Vec<TraceSession>,
    pub spans: Vec<TraceSpan>,
}

/// Which way the tree grows: children below their parent, or to its right.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LayoutDirection {
    #[default]
    Down,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphOptions {
    pub max_nodes: usize,
    pub max_calls_per_batch: usize,
    pub expanded: Vec<String>,
    #[serde(default)]
    pub direction: LayoutDirection,
}

impl Default for GraphOptions {
    fn default() -> Self {
        Self {
            max_nodes: 300,
            max_calls_per_batch: 8,
            expanded: Vec::new(),
            direction: LayoutDirection::Down,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub session_id: String,
    pub span_id: Option<String>,
    pub parent_id: Option<String>,
    pub depth: u32,
    pub lane: u32,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub duration_ms: u64,
    /// Epoch ms the span started; the session start for a session root. Synthetic for transcript runs.
    pub start_ms: i64,
    pub tokens: Option<TokenUsage>,
    pub expandable: bool,
    pub expanded: bool,
    pub children: Vec<String>,
    pub content_ref: Option<String>,
    pub error_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub call_count: u32,
    pub total_duration_ms: u64,
    pub avg_duration_ms: u64,
    pub error_count: u32,
    pub intensity: f64,
    pub label: String,
    pub tool_names: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphStats {
    pub node_count: usize,
    pub edge_count: usize,
    pub tool_call_count: u32,
    pub total_duration_ms: u64,
    pub dropped_nodes: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionGraph {
    pub sessions: Vec<TraceSession>,
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub stats: GraphStats,
    /// The direction the positions were laid out in; the canvas places edge handles to match.
    #[serde(default)]
    pub direction: LayoutDirection,
}
