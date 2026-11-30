//! Parsing of CLI output into the core agent contract.

use fluid_core::{AgentRequest, AgentResponse, PatchProposal, PluginError, TrustMode};
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::CliConfig;

pub(super) fn parse_json(stdout: &str, plugin: &str) -> Result<Value, PluginError> {
    let trimmed = stdout.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        return Ok(value);
    }
    // Some CLIs print one log line before their JSON result.
    for line in trimmed.lines().rev() {
        if let Ok(value) = serde_json::from_str::<Value>(line) {
            return Ok(value);
        }
    }
    // A model may narrate its work, then end with a pretty-printed object (optionally fenced).
    if let Some(start) = trimmed.rfind("\n{") {
        let tail = trimmed[start..].trim().trim_end_matches("```").trim_end();
        if let Ok(value) = serde_json::from_str::<Value>(tail) {
            return Ok(value);
        }
    }
    // Narration can also end on the same line as the object (`...delivery now.{"agent": ...}`).
    // The first `{` whose remainder is exactly one object is the answer; text after it still fails.
    for (start, _) in trimmed.match_indices('{') {
        let tail = trimmed[start..].trim_end_matches("```").trim_end();
        if let Ok(value @ Value::Object(_)) = serde_json::from_str::<Value>(tail) {
            return Ok(value);
        }
    }
    Err(PluginError::new(
        plugin,
        "agent CLI did not return valid JSON",
    ))
}

/// Some CLIs (opencode `--format json`) print one event per line instead of one JSON document.
/// Returns the concatenated text parts when at least one event carries text, otherwise `None` so
/// the caller can fall back to the single-document contract.
pub(super) fn event_stream_text(stdout: &str) -> Option<String> {
    let mut text = String::new();
    for line in stdout.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        let part = event.get("part");
        if event.get("type").and_then(Value::as_str) != Some("text") {
            continue;
        }
        if let Some(chunk) = part
            .and_then(|part| part.get("text"))
            .and_then(Value::as_str)
        {
            text.push_str(chunk);
        }
    }
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn parse_field<T: DeserializeOwned>(
    value: &Value,
    field: &str,
    plugin: &str,
) -> Result<Option<T>, PluginError> {
    match value.get(field) {
        None => Ok(None),
        Some(raw) => serde_json::from_value::<T>(raw.clone())
            .map(Some)
            .map_err(|error| {
                PluginError::new(plugin, format!("invalid `{field}` in agent JSON: {error}"))
            }),
    }
}

fn string_field(value: &Value, names: &[&str]) -> Option<String> {
    names
        .iter()
        .find_map(|name| value.get(*name).and_then(Value::as_str).map(str::to_string))
}

/// A message is a plain string, or an object carrying its text (`{"kind": "check", "text": ...}`).
fn message_text(item: &Value) -> Option<String> {
    match item {
        Value::String(text) => Some(text.clone()),
        Value::Object(_) => item.get("text").and_then(Value::as_str).map(str::to_string),
        _ => None,
    }
}

fn parse_messages(value: &Value, plugin: &str) -> Result<Vec<String>, PluginError> {
    if let Some(raw) = value.get("messages") {
        // Small models often answer with one string instead of a list of them.
        if let Some(text) = raw.as_str() {
            return Ok(vec![text.to_string()]);
        }
        let items = raw.as_array().ok_or_else(|| {
            PluginError::new(plugin, "invalid `messages` in agent JSON: expected a list")
        })?;
        return items
            .iter()
            .map(|item| {
                message_text(item).ok_or_else(|| {
                    PluginError::new(plugin, "invalid `messages` item in agent JSON: no text")
                })
            })
            .collect();
    }
    for key in ["text", "output", "result"] {
        if let Some(text) = value.get(key).and_then(Value::as_str) {
            return Ok(vec![text.to_string()]);
        }
    }
    Ok(Vec::new())
}

pub(in crate::agents) fn text_response(
    text: &str,
    request: &AgentRequest,
    config: &CliConfig,
) -> AgentResponse {
    let conversation = request
        .conversation_id
        .clone()
        .unwrap_or_else(|| request.task_key.clone());
    AgentResponse {
        agent: config.provider_id.clone(),
        session: format!("{}-{conversation}", config.provider_id),
        patches: Vec::new(),
        messages: vec![text.to_string()],
        narrative: None,
    }
}

/// The text of an event stream is the model's answer. When that answer is the one-object contract
/// (`messages` or `patches`), it is read like a document, so its messages reach the caller instead
/// of the whole JSON envelope. Any other text stays a plain message.
pub(in crate::agents) fn answer_response(
    answer: &str,
    request: &AgentRequest,
    config: &CliConfig,
) -> AgentResponse {
    if let Ok(value) = parse_json(answer, &config.plugin_id)
        && (value.get("messages").is_some() || value.get("patches").is_some())
        && let Ok(response) = to_agent_response(&value, request, &config.provider_id)
    {
        return response;
    }
    text_response(answer, request, config)
}

/// Drops a leading reasoning block: `ollama run` prints `Thinking...` / `...done thinking.` around
/// it, other models wrap it in `<think>` tags. Text without such a block is returned unchanged.
pub(super) fn strip_thinking(stdout: &str) -> &str {
    let trimmed = stdout.trim_start();
    for (open, close) in [
        ("Thinking...", "...done thinking."),
        ("<think>", "</think>"),
    ] {
        if trimmed.starts_with(open)
            && let Some(end) = trimmed.find(close)
        {
            return trimmed[end + close.len()..].trim();
        }
    }
    stdout.trim()
}

/// Stdout that is neither a final-answer stream nor an event stream: one agent JSON object, or the
/// model's plain text. CLIs without an envelope (`ollama run`) print text, sometimes JSON-looking
/// text that does not fit the contract; that text is the answer rather than a failed run.
pub(super) fn document_response(
    stdout: &str,
    request: &AgentRequest,
    config: &CliConfig,
) -> AgentResponse {
    let answer = match strip_thinking(stdout) {
        "" => stdout.trim(),
        answer => answer,
    };
    let Ok(value) = parse_json(answer, &config.plugin_id) else {
        return text_response(answer, request, config);
    };
    match to_agent_response(&value, request, &config.provider_id) {
        Ok(response) => response,
        Err(error) => {
            tracing::warn!(provider = %config.provider_id, %error, "agent JSON kept as text");
            text_response(answer, request, config)
        }
    }
}

pub(super) fn to_agent_response(
    value: &Value,
    request: &AgentRequest,
    provider_id: &str,
) -> Result<AgentResponse, PluginError> {
    if !value.is_object() {
        return Err(PluginError::new(
            provider_id,
            "agent JSON must be an object",
        ));
    }
    let patches = match parse_field::<Vec<PatchProposal>>(value, "patches", provider_id)? {
        Some(patches) => patches,
        None => match parse_field::<PatchProposal>(value, "patch", provider_id)? {
            Some(patch) => vec![patch],
            None => Vec::new(),
        },
    };
    let mut messages = parse_messages(value, provider_id)?;
    if matches!(request.trust, TrustMode::Edit | TrustMode::Auto)
        && value.get("checkpoint").and_then(Value::as_bool) == Some(true)
    {
        messages.push(crate::agents::checkpoint_notice());
    }
    Ok(AgentResponse {
        agent: string_field(value, &["agent"]).unwrap_or_else(|| provider_id.to_string()),
        session: string_field(value, &["session", "sessionID", "session_id"])
            .unwrap_or_else(|| format!("{provider_id}-{}", request.task_key)),
        patches,
        messages,
        narrative: value
            .get("narrative")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}
