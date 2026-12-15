//! Attribute lookup, content filtering and scalar parsing for OTLP spans.

use std::collections::BTreeMap;

use fluid_core::session_graph::{SpanAttribute, TokenUsage};

use crate::settings::{CaptureLevel, CaptureLevels};
use serde_json::Value;

use super::{
    MAX_VALUE_CHARS,
    wire::{OtlpAttribute, OtlpSpan},
};

const MAX_ATTRIBUTES: usize = 64;
const MAX_FINISH_REASONS: usize = 8;

const MAPPED_KEYS: [&str; 35] = [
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
    "usage.cache_creation.input_tokens",
    "gen_ai.usage.cache_creation.input_tokens",
    "usage.reasoning.output_tokens",
    "gen_ai.usage.reasoning.output_tokens",
    "error.type",
    "gen_ai.agent.id",
    "gen_ai.agent.version",
    "gen_ai.agent.description",
    "gen_ai.request.model",
    "gen_ai.response.model",
    "gen_ai.response.finish_reasons",
    "gen_ai.tool.type",
    "gen_ai.skill.name",
    "gen_ai.skill.source.uri",
    "fluid.conversation.id",
];

const MESSAGE_MARKERS: [&str; 7] = [
    "prompt",
    "completion",
    "message",
    "instructions",
    "input.value",
    "output.value",
    "messages",
];
const ARGUMENT_MARKERS: [&str; 1] = ["arguments"];
const RESULT_MARKERS: [&str; 2] = ["tool.result", "tool.call.result"];
/// Appended to a value a cap cut, so a reader never mistakes it for the whole text.
const TRUNCATED_MARK: &str = "…[truncated]";

pub(super) fn collect_attributes(
    raw: &OtlpSpan,
    resource: &[OtlpAttribute],
    capture: &CaptureLevels,
) -> (Vec<SpanAttribute>, bool) {
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    let mut has_content = false;
    let mut insert = |key: String, value: Option<String>| {
        let Some(value) = value else { return };
        if key.is_empty() || MAPPED_KEYS.contains(&key.as_str()) {
            return;
        }
        let level = content_level(&key);
        if level.is_some_and(|level| !capture.contains(&level)) {
            return;
        }
        has_content |= level.is_some();
        values.entry(key).or_insert(value);
    };
    for attribute in resource {
        insert(
            format!("resource.{}", attribute.key),
            marked_value(&attribute.value),
        );
    }
    for attribute in &raw.attributes {
        insert(attribute.key.clone(), marked_value(&attribute.value));
    }
    for event in &raw.events {
        for attribute in &event.attributes {
            insert(
                format!("event.{}", attribute.key),
                marked_value(&attribute.value),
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

pub(super) fn event_error(raw: &OtlpSpan) -> Option<String> {
    raw.events
        .iter()
        .find(|event| event.name.contains("exception"))
        .and_then(|event| {
            lookup(&event.attributes, &["exception.type", "error.type"])
                .or_else(|| trimmed(&event.name))
        })
}

pub(super) fn token_usage(attributes: &[OtlpAttribute]) -> Option<TokenUsage> {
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
    let cache_write = lookup(
        attributes,
        &[
            "usage.cache_creation.input_tokens",
            "gen_ai.usage.cache_creation.input_tokens",
        ],
    );
    let reasoning = lookup(
        attributes,
        &[
            "usage.reasoning.output_tokens",
            "gen_ai.usage.reasoning.output_tokens",
        ],
    );
    if [&input, &output, &cache, &cache_write, &reasoning]
        .iter()
        .all(|value| value.is_none())
    {
        return None;
    }
    // `input` is the reported `gen_ai.usage.input_tokens` as is: the convention defines it as
    // including cached input, so no cache count is added here (ADR-0085).
    Some(TokenUsage {
        input: parse_u64(input.as_deref()),
        output: parse_u64(output.as_deref()),
        cache_read: parse_u64(cache.as_deref()),
        cache_write: parse_u64(cache_write.as_deref()),
        reasoning_output: parse_u64(reasoning.as_deref()),
    })
}

/// `gen_ai.response.finish_reasons` is a string array in OTLP; a lone string is accepted too.
pub(super) fn finish_reasons(attributes: &[OtlpAttribute]) -> Vec<String> {
    let Some(attribute) = attributes
        .iter()
        .find(|attribute| attribute.key == "gen_ai.response.finish_reasons")
    else {
        return Vec::new();
    };
    let list = attribute
        .value
        .get("arrayValue")
        .and_then(|array| array.get("values"))
        .and_then(Value::as_array);
    match list {
        Some(values) => values
            .iter()
            .filter_map(attribute_value)
            .filter(|reason| !reason.is_empty())
            .take(MAX_FINISH_REASONS)
            .collect(),
        None => attribute_value(&attribute.value)
            .filter(|reason| !reason.is_empty())
            .into_iter()
            .collect(),
    }
}

pub(super) fn lookup(attributes: &[OtlpAttribute], names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        attributes
            .iter()
            .find(|attribute| attribute.key == *name)
            .and_then(|attribute| attribute_value(&attribute.value))
    })
}

pub(super) fn attribute_value(value: &Value) -> Option<String> {
    full_text(value).map(|text| text.chars().take(MAX_VALUE_CHARS).collect())
}

fn full_text(value: &Value) -> Option<String> {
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
        if text.is_some() {
            return text;
        }
    }
    None
}

/// The capture level a key belongs to, or `None` for metadata. Results and arguments are checked
/// before messages so `gen_ai.tool.call.result` is never read as a message.
fn content_level(key: &str) -> Option<CaptureLevel> {
    let lowered = key.to_ascii_lowercase();
    let has = |markers: &[&str]| markers.iter().any(|marker| lowered.contains(marker));
    if has(&RESULT_MARKERS) {
        Some(CaptureLevel::Results)
    } else if has(&ARGUMENT_MARKERS) {
        Some(CaptureLevel::ToolArgs)
    } else if has(&MESSAGE_MARKERS) {
        Some(CaptureLevel::Messages)
    } else {
        None
    }
}

/// `attribute_value`, but a value cut at the character cap ends with a visible mark.
fn marked_value(value: &Value) -> Option<String> {
    let full = full_text(value)?;
    if full.chars().count() > MAX_VALUE_CHARS {
        let keep = MAX_VALUE_CHARS - TRUNCATED_MARK.chars().count();
        let mut cut: String = full.chars().take(keep).collect();
        cut.push_str(TRUNCATED_MARK);
        Some(cut)
    } else {
        Some(full)
    }
}

pub(super) fn normalize_id(raw: &str) -> Option<String> {
    let hex = raw.trim().trim_start_matches("0x");
    (!hex.is_empty() && hex.len() <= 64 && hex.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| hex.to_ascii_lowercase())
}

pub(super) fn parse_nanos(raw: Option<&str>) -> i64 {
    raw.and_then(|value| value.trim().parse::<u128>().ok())
        .and_then(|nanos| i64::try_from(nanos / 1_000_000).ok())
        .unwrap_or(0)
}

fn parse_u64(raw: Option<&str>) -> u64 {
    raw.and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

pub(super) fn trimmed(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.chars().take(MAX_VALUE_CHARS).collect())
}
