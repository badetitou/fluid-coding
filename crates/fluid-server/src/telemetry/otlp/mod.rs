//! Untrusted OTLP/HTTP JSON -> frozen `TraceSpan`. Only a pinned GenAI subset is mapped; every
//! other attribute is capped, sorted and kept as metadata unless it carries prompt/tool content.

mod attributes;
mod wire;

use fluid_core::session_graph::TraceSpan;

use crate::settings::CaptureLevels;

use attributes::{
    collect_attributes, event_error, finish_reasons, lookup, normalize_id, parse_nanos,
    token_usage, trimmed,
};
pub(crate) use wire::ExportTraceServiceRequest;
use wire::{OtlpAttribute, OtlpSpan};

pub(crate) const MAX_VALUE_CHARS: usize = 256;

pub(crate) fn parse(bytes: &[u8]) -> Result<ExportTraceServiceRequest, serde_json::Error> {
    serde_json::from_slice(bytes)
}

pub(crate) fn spans(
    request: &ExportTraceServiceRequest,
    capture_content: &CaptureLevels,
) -> Vec<TraceSpan> {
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
    capture_content: &CaptureLevels,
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
    // fluid tags each run with its chat; a provider's own conversation id is the fallback.
    let conversation = lookup(resource, &[crate::telemetry::CONVERSATION_ATTRIBUTE])
        .or_else(|| {
            lookup(
                &raw.attributes,
                &[
                    "conversation.id",
                    "gen_ai.conversation.id",
                    crate::telemetry::CONVERSATION_ATTRIBUTE,
                ],
            )
        })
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
    let content_ref = if has_content {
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
        agent_id: lookup(&raw.attributes, &["gen_ai.agent.id"]),
        agent_version: lookup(&raw.attributes, &["gen_ai.agent.version"]),
        agent_description: lookup(&raw.attributes, &["gen_ai.agent.description"]),
        request_model: lookup(&raw.attributes, &["gen_ai.request.model"]),
        response_model: lookup(&raw.attributes, &["gen_ai.response.model"]),
        finish_reasons: finish_reasons(&raw.attributes),
        tool_type: lookup(&raw.attributes, &["gen_ai.tool.type"]),
        skill_name: lookup(&raw.attributes, &["gen_ai.skill.name"]),
        skill_source_uri: lookup(&raw.attributes, &["gen_ai.skill.source.uri"]),
        cost: None,
    }
}
