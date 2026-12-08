//! Parsing of an agent's final message into the core agent contract.

use fluid_core::{AgentRequest, AgentResponse, PatchProposal, PluginError, TrustMode};
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::AcpConfig;

pub(super) fn parse_json(stdout: &str, plugin: &str) -> Result<Value, PluginError> {
    let trimmed = stdout.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        return Ok(value);
    }
    // Some CLIs print one log line before their JSON result. Only an object counts: a line of a
    // pretty-printed answer can be a bare JSON string (its last message).
    for line in trimmed.lines().rev() {
        if let Ok(value @ Value::Object(_)) = serde_json::from_str::<Value>(line) {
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
    // A fenced block, with prose before or after it (Claude closes the fence, then explains).
    if let Some(value) = fenced_objects(trimmed).pop() {
        return Ok(value);
    }
    Err(PluginError::new(
        plugin,
        "agent CLI did not return valid JSON",
    ))
}

/// The JSON objects inside ``` fences, in order.
fn fenced_objects(text: &str) -> Vec<Value> {
    let objects = text.split("```").skip(1).step_by(2).filter_map(|block| {
        let body = block.strip_prefix("json").unwrap_or(block);
        serde_json::from_str::<Value>(body.trim())
            .ok()
            .filter(Value::is_object)
    });
    objects.collect()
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
    config: &AcpConfig,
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
    config: &AcpConfig,
) -> AgentResponse {
    if let Ok(value) = parse_json(answer, &config.plugin_id)
        // A `findings` list (the AI review's answer, #319) is the caller's own contract: the text goes
        // to it whole, whether the agent wrapped it in `messages` fields or not.
        && value.get("findings").is_none()
        && (value.get("messages").is_some() || value.get("patches").is_some())
        && let Ok(response) = to_agent_response(&value, request, &config.provider_id)
    {
        return response;
    }
    text_response(answer, request, config)
}

/// Shown when a `task` run returns patches: task mode shapes issues, it never proposes code.
pub(super) const TASK_PATCHES_DROPPED: &str = "The agent returned patches in task mode; they were dropped. Switch to ask or auto to change code.";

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
    // Task mode never proposes code (ADR-0058): patches the agent returned anyway are dropped, and
    // the user is told so instead of seeing them vanish.
    let patches = if request.trust == TrustMode::Task && !patches.is_empty() {
        tracing::warn!(
            provider_id,
            count = patches.len(),
            "task run returned patches; dropped"
        );
        messages.push(TASK_PATCHES_DROPPED.to_string());
        Vec::new()
    } else {
        patches
    };
    if matches!(request.trust, TrustMode::Ask | TrustMode::Auto)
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
