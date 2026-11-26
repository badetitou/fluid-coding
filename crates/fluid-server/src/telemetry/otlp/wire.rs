//! Untrusted OTLP/HTTP JSON wire shapes. Everything defaults so partial batches still parse.

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExportTraceServiceRequest {
    #[serde(default)]
    pub(crate) resource_spans: Vec<ResourceSpan>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResourceSpan {
    #[serde(default)]
    pub(super) resource: Option<Resource>,
    #[serde(default)]
    pub(super) scope_spans: Vec<ScopeSpan>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Resource {
    #[serde(default)]
    pub(super) attributes: Vec<OtlpAttribute>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ScopeSpan {
    #[serde(default)]
    pub(super) spans: Vec<OtlpSpan>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OtlpSpan {
    #[serde(default)]
    pub(super) trace_id: String,
    #[serde(default)]
    pub(super) span_id: String,
    #[serde(default)]
    pub(super) parent_span_id: Option<String>,
    #[serde(default)]
    pub(super) name: String,
    #[serde(default)]
    pub(super) start_time_unix_nano: Option<String>,
    #[serde(default)]
    pub(super) end_time_unix_nano: Option<String>,
    #[serde(default)]
    pub(super) status: Option<Status>,
    #[serde(default)]
    pub(super) attributes: Vec<OtlpAttribute>,
    #[serde(default)]
    pub(super) events: Vec<OtlpEvent>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Status {
    #[serde(default)]
    pub(super) code: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OtlpEvent {
    #[serde(default)]
    pub(super) name: String,
    #[serde(default)]
    pub(super) attributes: Vec<OtlpAttribute>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OtlpAttribute {
    #[serde(default)]
    pub(super) key: String,
    #[serde(default)]
    pub(super) value: Value,
}
