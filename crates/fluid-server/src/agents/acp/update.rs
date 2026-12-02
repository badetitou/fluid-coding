//! Maps ACP `session/update` notifications to `AgentEvent`s. No I/O: the wire format is external, so
//! this module is pinned by the fixtures in `fixtures/acp/` (one of them recorded from a real
//! `opencode acp`). An update it does not know is logged and skipped, never an error (ADR-0054).
//!
//! The mapper keeps one thing between updates: a call that arrives as `pending` is held until it
//! moves. opencode announces a shell call as `pending` with the title `shell` and no command, and
//! sends the command only with the update that starts it, so the dock would show a nameless call.
//! claude-agent-acp 0.113.0 keeps a call `pending` until it completes and streams the arguments in
//! `tool_call_update`s, so a held call also starts once its raw input is no longer empty.

use std::collections::HashSet;

use agent_client_protocol::v1::schema::{
    ContentBlock, SessionNotification, SessionUpdate, ToolCall, ToolCallContent, ToolCallStatus,
    ToolCallUpdate, ToolCallUpdateFields, ToolKind, Usage,
};
use fluid_core::{AgentEvent, ContextUsage, ToolActivity, ToolStatus};
use serde_json::Value;

#[derive(Default)]
pub(super) struct Mapper {
    /// Calls announced as `pending`, by id, in the order they came.
    held: Vec<ToolCall>,
    shown: HashSet<String>,
    /// Raw inputs of calls shown since the last `drain_started`, as `(call id, input)`. The team run
    /// reads the lead's `delegate` inputs here to link a delegation to its call (ADR-0055).
    started: Vec<(String, Value)>,
}

impl Mapper {
    /// Maps the params of one `session/update` notification. A shape the crate cannot read is skipped
    /// with a warning, so one odd update never ends the run.
    pub(super) fn params(&mut self, params: &Value) -> Vec<AgentEvent> {
        match serde_json::from_value::<SessionNotification>(params.clone()) {
            Ok(notification) => self.update(&notification.update),
            Err(error) => {
                let kind = params
                    .pointer("/update/sessionUpdate")
                    .and_then(Value::as_str)
                    .unwrap_or("?");
                tracing::warn!(%error, kind, "unreadable ACP session update skipped");
                Vec::new()
            }
        }
    }

    pub(super) fn update(&mut self, update: &SessionUpdate) -> Vec<AgentEvent> {
        match update {
            SessionUpdate::AgentMessageChunk(chunk) => match &chunk.content {
                ContentBlock::Text(text) if !text.text.is_empty() => {
                    vec![AgentEvent::Text(text.text.clone())]
                }
                _ => Vec::new(),
            },
            SessionUpdate::ToolCall(call) => self.call(call.clone()),
            SessionUpdate::ToolCallUpdate(update) => self.updated(update),
            SessionUpdate::UsageUpdate(usage) => vec![AgentEvent::Context(ContextUsage {
                used: usage.used,
                size: usage.size,
            })],
            SessionUpdate::AgentThoughtChunk(_)
            | SessionUpdate::UserMessageChunk(_)
            | SessionUpdate::Plan(_)
            | SessionUpdate::PlanUpdate(_)
            | SessionUpdate::PlanRemoved(_)
            | SessionUpdate::AvailableCommandsUpdate(_)
            | SessionUpdate::CurrentModeUpdate(_)
            | SessionUpdate::ConfigOptionUpdate(_)
            | SessionUpdate::SessionInfoUpdate(_) => {
                tracing::trace!("ACP session update not shown in the dock");
                Vec::new()
            }
            other => {
                tracing::warn!(update = ?std::mem::discriminant(other), "unknown ACP session update skipped");
                Vec::new()
            }
        }
    }

    /// The inputs of the calls shown since the last call, oldest first.
    pub(super) fn drain_started(&mut self) -> Vec<(String, Value)> {
        std::mem::take(&mut self.started)
    }

    /// Starts every call still held, at the end of the turn: a call that never moved is still shown.
    pub(super) fn flush(&mut self) -> Vec<AgentEvent> {
        let held = std::mem::take(&mut self.held);
        held.into_iter().flat_map(|call| self.start(call)).collect()
    }

    fn call(&mut self, call: ToolCall) -> Vec<AgentEvent> {
        if call.status == ToolCallStatus::Pending {
            self.held.push(call);
            return Vec::new();
        }
        self.start(call)
    }

    fn updated(&mut self, update: &ToolCallUpdate) -> Vec<AgentEvent> {
        let fields = &update.fields;
        let id = update.tool_call_id.to_string();
        if let Some(position) = self
            .held
            .iter()
            .position(|call| *call.tool_call_id.0 == *id)
        {
            let mut call = self.held[position].clone();
            merge(&mut call, fields);
            if call.status == ToolCallStatus::Pending && !has_input(&call) {
                self.held[position] = call;
                return Vec::new();
            }
            self.held.remove(position);
            return self.start(call);
        }
        // A call already shown can still get its arguments later (Claude streams them): the team run
        // needs the complete input to match a `delegate` call.
        if let Some(input) = &fields.raw_input {
            self.started.push((id.clone(), input.clone()));
        }
        let Some(status) = fields.status.and_then(settled) else {
            return Vec::new();
        };
        let content = fields.content.as_deref().unwrap_or_default();
        vec![AgentEvent::ToolFinished {
            id,
            status,
            output: output_text(content, fields.raw_output.as_ref()),
        }]
    }

    /// Shows a call as running, and as finished too when it was reported already settled.
    fn start(&mut self, call: ToolCall) -> Vec<AgentEvent> {
        let id = call.tool_call_id.to_string();
        if !self.shown.insert(id.clone()) {
            return Vec::new();
        }
        if let Some(input) = &call.raw_input {
            self.started.push((id.clone(), input.clone()));
        }
        let activity = ToolActivity {
            id: id.clone(),
            name: tool_name(call.kind, call.name.as_deref()),
            summary: ToolActivity::preview(&summary(&call)),
            status: ToolStatus::Running,
            output: None,
            run: None,
            position: 0,
            question: None,
        };
        let mut events = vec![AgentEvent::ToolStarted(activity)];
        if let Some(status) = settled(call.status) {
            let output = output_text(&call.content, call.raw_output.as_ref());
            events.push(AgentEvent::ToolFinished { id, status, output });
        }
        events
    }
}

/// Whether the call carries arguments yet: a non-empty object, or any other non-null value.
fn has_input(call: &ToolCall) -> bool {
    match &call.raw_input {
        None | Some(Value::Null) => false,
        Some(Value::Object(map)) => !map.is_empty(),
        Some(_) => true,
    }
}

/// Applies an update's fields to the call it is about.
fn merge(call: &mut ToolCall, fields: &ToolCallUpdateFields) {
    if let Some(kind) = fields.kind {
        call.kind = kind;
    }
    if let Some(status) = fields.status {
        call.status = status;
    }
    if let Some(title) = &fields.title {
        call.title.clone_from(title);
    }
    if let Some(name) = &fields.name {
        call.name = Some(name.clone());
    }
    if let Some(content) = &fields.content {
        call.content.clone_from(content);
    }
    if fields.raw_input.is_some() {
        call.raw_input.clone_from(&fields.raw_input);
    }
    if fields.raw_output.is_some() {
        call.raw_output.clone_from(&fields.raw_output);
    }
}

/// Token usage the agent reports at the end of a turn (`PromptResponse.usage`).
pub(super) fn usage_event(usage: &Usage) -> AgentEvent {
    AgentEvent::Usage(fluid_core::TokenUsage {
        input: usage.input_tokens,
        output: usage.output_tokens,
        cache_read: usage.cached_read_tokens.unwrap_or(0),
    })
}

/// The name the dock shows for a call: the ACP kind for the standard kinds, otherwise the agent's own.
pub(super) fn tool_name(kind: ToolKind, name: Option<&str>) -> String {
    let label = match kind {
        ToolKind::Execute => "shell",
        ToolKind::Read => "read",
        ToolKind::Edit => "edit",
        ToolKind::Delete => "delete",
        ToolKind::Move => "move",
        ToolKind::Search => "search",
        ToolKind::Fetch => "fetch",
        ToolKind::Think => "think",
        ToolKind::SwitchMode => "mode",
        _ => {
            return name
                .filter(|name| !name.is_empty())
                .unwrap_or("tool")
                .into();
        }
    };
    label.into()
}

fn settled(status: ToolCallStatus) -> Option<ToolStatus> {
    match status {
        ToolCallStatus::Completed => Some(ToolStatus::Done),
        ToolCallStatus::Failed => Some(ToolStatus::Failed),
        _ => None,
    }
}

/// A short preview of the call's input: the command or path when the agent sent one, else its title.
fn summary(call: &ToolCall) -> String {
    let from_input = call.raw_input.as_ref().and_then(|input| {
        [
            "command",
            "cmd",
            "filePath",
            "file_path",
            "path",
            "pattern",
            "url",
        ]
        .iter()
        .find_map(|key| input.get(key).and_then(Value::as_str))
    });
    from_input.unwrap_or(&call.title).to_string()
}

/// The text a finished call returned: its text content, a diff's path, or the raw output.
fn output_text(content: &[ToolCallContent], raw: Option<&Value>) -> Option<String> {
    let parts: Vec<String> = content
        .iter()
        .filter_map(|item| match item {
            ToolCallContent::Content(content) => match &content.content {
                ContentBlock::Text(text) => Some(text.text.clone()),
                _ => None,
            },
            ToolCallContent::Diff(diff) => Some(format!("Edited {}", diff.path.display())),
            _ => None,
        })
        .collect();
    let text = if parts.is_empty() {
        raw.map(raw_text).unwrap_or_default()
    } else {
        parts.join("\n")
    };
    let text = text.trim();
    (!text.is_empty()).then(|| ToolActivity::preview(text))
}

fn raw_text(raw: &Value) -> String {
    match raw {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        // A bare metadata object (opencode's `{"metadata": {...}}`) says nothing worth showing.
        other
            if other.get("metadata").is_some()
                && other.as_object().is_some_and(|o| o.len() == 1) =>
        {
            String::new()
        }
        other => ["output", "stdout", "text"]
            .iter()
            .find_map(|key| other.get(key).and_then(Value::as_str))
            .map_or_else(|| other.to_string(), str::to_string),
    }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
