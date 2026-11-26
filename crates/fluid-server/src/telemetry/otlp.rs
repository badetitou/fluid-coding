//! Untrusted OTLP/HTTP JSON -> frozen `TraceSpan`. Only a pinned GenAI subset is mapped; every
//! other attribute is capped, sorted and kept as metadata unless it carries prompt/tool content.

use std::collections::BTreeMap;

use fluid_core::session_graph::{SpanAttribute, TokenUsage, TraceSpan};
use serde::Deserialize;
use serde_json::Value;

pub(crate) const MAX_VALUE_CHARS: usize = 256;
const MAX_ATTRIBUTES: usize = 64;

const MAPPED_KEYS: [&str; 21] = [
    "operation.name",
    "gen_ai.operation.name",
    "provider.name",
    "gen_ai.provider.name",
    "session.id",
    "gen_ai.session.id",
    "conversation.id",
    "gen_ai.conversation.id",
    "agent.name",
    "gen_ai.agent.name",
    "tool.name",
    "gen_ai.tool.name",
    "tool.call.id",
    "gen_ai.tool.call.id",
    "usage.input_tokens",
    "gen_ai.usage.input_tokens",
    "usage.output_tokens",
    "gen_ai.usage.output_tokens",
    "usage.cache_read.input_tokens",
    "gen_ai.usage.cache_read.input_tokens",
    "error.type",
];

const CONTENT_MARKERS: [&str; 9] = [
    "prompt",
    "completion",
    "messages",
    "message",
    "arguments",
    "tool.result",
    "tool.call.result",
    "input.value",
    "output.value",
];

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
    resource: Option<Resource>,
    #[serde(default)]
    scope_spans: Vec<ScopeSpan>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Resource {
    #[serde(default)]
    attributes: Vec<OtlpAttribute>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScopeSpan {
    #[serde(default)]
    spans: Vec<OtlpSpan>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OtlpSpan {
    #[serde(default)]
    trace_id: String,
    #[serde(default)]
    span_id: String,
    #[serde(default)]
    parent_span_id: Option<String>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    start_time_unix_nano: Option<String>,
    #[serde(default)]
    end_time_unix_nano: Option<String>,
    #[serde(default)]
    status: Option<Status>,
    #[serde(default)]
    attributes: Vec<OtlpAttribute>,
    #[serde(default)]
    events: Vec<OtlpEvent>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    #[serde(default)]
    code: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OtlpEvent {
    #[serde(default)]
    name: String,
    #[serde(default)]
    attributes: Vec<OtlpAttribute>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OtlpAttribute {
    #[serde(default)]
    key: String,
    #[serde(default)]
    value: Value,
}

pub(crate) fn parse(bytes: &[u8]) -> Result<ExportTraceServiceRequest, serde_json::Error> {
    serde_json::from_slice(bytes)
}

pub(crate) fn spans(request: &ExportTraceServiceRequest, capture_content: bool) -> Vec<TraceSpan> {
    let mut mapped = Vec::new();
    let mut ordinal = 0usize;
    for resource_span in &request.resource_spans {
        let resource = resource_span
            .resource
            .as_ref()
            .map(|value| value.attributes.as_slice())
            .unwrap_or_default();
        for scope_span in &resource_span.scope_spans {
            for span in &scope_span.spans {
                ordinal += 1;
                mapped.push(map_span(span, resource, ordinal, capture_content));
            }
        }
    }
    mapped
}

fn map_span(
    raw: &OtlpSpan,
    resource: &[OtlpAttribute],
    ordinal: usize,
    capture_content: bool,
) -> TraceSpan {
    let span_id = normalize_id(&raw.span_id).unwrap_or_else(|| format!("span-{ordinal}"));
    let trace_id = normalize_id(&raw.trace_id).unwrap_or_else(|| format!("trace-{ordinal}"));
    let parent_span_id = raw.parent_span_id.as_deref().and_then(normalize_id);
    let start_ms = parse_nanos(raw.start_time_unix_nano.as_deref());
    let end_ms = parse_nanos(raw.end_time_unix_nano.as_deref());
    let operation = lookup(
        &raw.attributes,
        &["operation.name", "gen_ai.operation.name"],
    )
    .or_else(|| trimmed(&raw.name))
    .unwrap_or_else(|| "unknown".into());
    let name = trimmed(&raw.name).unwrap_or_else(|| operation.clone());
    let conversation = lookup(
        &raw.attributes,
        &["conversation.id", "gen_ai.conversation.id"],
    )
    .map(|value| crate::session_traces::safe_id(&value))
    .filter(|value| !value.is_empty())
    .unwrap_or_else(|| crate::session_traces::safe_id(&trace_id));
    let session_id = lookup(&raw.attributes, &["session.id", "gen_ai.session.id"])
        .map(|value| crate::session_traces::safe_id(&value))
        .filter(|value| !value.is_empty());
    let error_type = lookup(&raw.attributes, &["error.type", "exception.type"])
        .or_else(|| event_error(raw))
        .or_else(|| {
            (raw.status.as_ref().is_some_and(|status| status.code == 2)).then(|| "error".into())
        });
    let (attributes, has_content) = collect_attributes(raw, resource, capture_content);
    let content_ref = if capture_content && has_content {
        Some(format!("otlp:{span_id}"))
    } else {
        None
    };
    TraceSpan {
        span_id,
        parent_span_id,
        trace_id,
        conversation_id: Some(conversation),
        session_id,
        operation,
        name,
        agent_name: lookup(&raw.attributes, &["agent.name", "gen_ai.agent.name"]),
        provider_name: lookup(&raw.attributes, &["provider.name", "gen_ai.provider.name"]),
        start_ms,
        end_ms,
        duration_ms: end_ms.saturating_sub(start_ms).max(0) as u64,
        tokens: token_usage(&raw.attributes),
        error_type,
        tool_name: lookup(&raw.attributes, &["tool.name", "gen_ai.tool.name"]),
        tool_call_id: lookup(&raw.attributes, &["tool.call.id", "gen_ai.tool.call.id"]),
        content_ref,
        attributes,
    }
}

fn collect_attributes(
    raw: &OtlpSpan,
    resource: &[OtlpAttribute],
    capture_content: bool,
) -> (Vec<SpanAttribute>, bool) {
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    let mut has_content = false;
    let mut insert = |key: String, value: Option<String>| {
        let Some(value) = value else { return };
        if key.is_empty() || MAPPED_KEYS.contains(&key.as_str()) {
            return;
        }
        let content = is_content_key(&key);
        if content && !capture_content {
            return;
        }
        has_content |= content;
        values.entry(key).or_insert(value);
    };
    for attribute in resource {
        insert(
            format!("resource.{}", attribute.key),
            attribute_value(&attribute.value),
        );
    }
    for attribute in &raw.attributes {
        insert(attribute.key.clone(), attribute_value(&attribute.value));
    }
    for event in &raw.events {
        for attribute in &event.attributes {
            insert(
                format!("event.{}", attribute.key),
                attribute_value(&attribute.value),
            );
        }
    }
    let attributes = values
        .into_iter()
        .take(MAX_ATTRIBUTES)
        .map(|(key, value)| SpanAttribute { key, value })
        .collect();
    (attributes, has_content)
}

fn event_error(raw: &OtlpSpan) -> Option<String> {
    raw.events
        .iter()
        .find(|event| event.name.contains("exception"))
        .and_then(|event| {
            lookup(&event.attributes, &["exception.type", "error.type"])
                .or_else(|| trimmed(&event.name))
        })
}

fn token_usage(attributes: &[OtlpAttribute]) -> Option<TokenUsage> {
    let input = lookup(
        attributes,
        &["usage.input_tokens", "gen_ai.usage.input_tokens"],
    );
    let output = lookup(
        attributes,
        &["usage.output_tokens", "gen_ai.usage.output_tokens"],
    );
    let cache = lookup(
        attributes,
        &[
            "usage.cache_read.input_tokens",
            "gen_ai.usage.cache_read.input_tokens",
        ],
    );
    if input.is_none() && output.is_none() && cache.is_none() {
        return None;
    }
    Some(TokenUsage {
        input: parse_u64(input.as_deref()),
        output: parse_u64(output.as_deref()),
        cache_read: parse_u64(cache.as_deref()),
    })
}

fn lookup(attributes: &[OtlpAttribute], names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        attributes
            .iter()
            .find(|attribute| attribute.key == *name)
            .and_then(|attribute| attribute_value(&attribute.value))
    })
}

fn attribute_value(value: &Value) -> Option<String> {
    let object = value.as_object()?;
    for (key, raw) in object {
        let text = match key.as_str() {
            "stringValue" => raw.as_str().map(str::to_string),
            "intValue" => raw
                .as_str()
                .map(str::to_string)
                .or_else(|| raw.as_i64().map(|number| number.to_string()))
                .or_else(|| raw.as_u64().map(|number| number.to_string())),
            "doubleValue" => raw
                .as_f64()
                .or_else(|| raw.as_str().and_then(|text| text.parse::<f64>().ok()))
                .map(|number| number.to_string()),
            "boolValue" => raw.as_bool().map(|flag| flag.to_string()),
            _ => None,
        };
        if let Some(text) = text {
            return Some(text.chars().take(MAX_VALUE_CHARS).collect());
        }
    }
    None
}

fn is_content_key(key: &str) -> bool {
    let lowered = key.to_ascii_lowercase();
    CONTENT_MARKERS
        .iter()
        .any(|marker| lowered.contains(marker))
}

fn normalize_id(raw: &str) -> Option<String> {
    let hex = raw.trim().trim_start_matches("0x");
    (!hex.is_empty() && hex.len() <= 64 && hex.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| hex.to_ascii_lowercase())
}

fn parse_nanos(raw: Option<&str>) -> i64 {
    raw.and_then(|value| value.trim().parse::<u128>().ok())
        .and_then(|nanos| i64::try_from(nanos / 1_000_000).ok())
        .unwrap_or(0)
}

fn parse_u64(raw: Option<&str>) -> u64 {
    raw.and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn trimmed(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.chars().take(MAX_VALUE_CHARS).collect())
}
