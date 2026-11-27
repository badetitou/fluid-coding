//! Maps opencode's live server events (`GET /api/event`) onto the agent progress contract (ADR-0042).
//! Pure: no I/O. The caller feeds every event of the run's stream, in order, and forwards what comes
//! back. A running tool is announced when opencode calls it, not when it finishes.

use std::collections::{HashMap, HashSet};

use fluid_core::{AgentEvent, ToolActivity, ToolStatus};
use serde_json::Value;

use super::form;
use crate::agents::cli::stream::input_summary;

/// What one event changed for the caller.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Update {
    pub(super) events: Vec<AgentEvent>,
    /// A permission the agent asked for: `(session id, permission id)`.
    pub(super) permission: Option<(String, String)>,
    /// The root session failed or was interrupted; the message says why.
    pub(super) failure: Option<String>,
    /// A question the agent asks and waits on: `(session id, form id)` (ADR-0044).
    pub(super) question: Option<(String, String)>,
}

/// The state of one run, keyed by session. Sub-agents run in their own sessions; their events are
/// nested under the tool call that started them once opencode names that session.
#[derive(Debug)]
pub(super) struct LiveRun {
    root: String,
    /// Child session id to the call that started it, learned from the call's metadata.
    children: HashMap<String, String>,
    /// Tool names by call id, from the moment the model names the call.
    names: HashMap<String, String>,
    /// Sessions whose execution has started and not yet ended.
    active: HashSet<String>,
    /// Inbox items queued but not yet delivered. A finished sub-agent queues its result for the parent.
    pending_inbox: HashSet<String>,
    root_started: bool,
    /// Text parts that streamed deltas, so their final text is not shown twice.
    streamed: HashSet<String>,
    /// Events of a session not yet linked to a call; shown once the link is known.
    orphans: HashMap<String, Vec<AgentEvent>>,
    answer: String,
}

impl LiveRun {
    pub(super) fn new(root_session: &str) -> Self {
        Self {
            root: root_session.to_string(),
            children: HashMap::new(),
            names: HashMap::new(),
            active: HashSet::new(),
            pending_inbox: HashSet::new(),
            root_started: false,
            streamed: HashSet::new(),
            orphans: HashMap::new(),
            answer: String::new(),
        }
    }

    /// True once the root has run and nothing is executing or queued. A sub-agent that finishes
    /// wakes its parent with a new execution, so the caller also waits a short grace period.
    pub(super) fn idle(&self) -> bool {
        self.root_started && self.active.is_empty() && self.pending_inbox.is_empty()
    }

    /// The root session's answer text, in the order it was written.
    pub(super) fn answer(&self) -> &str {
        &self.answer
    }

    pub(super) fn apply(&mut self, event: &Value) -> Update {
        let kind = event
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let data = event.get("data").unwrap_or(&Value::Null);
        let session = str_field(data, "sessionID").unwrap_or_default();
        let mut update = Update::default();
        match kind {
            "session.execution.started" => {
                if session == self.root {
                    self.root_started = true;
                }
                self.active.insert(session);
            }
            "session.execution.succeeded" => {
                self.active.remove(&session);
            }
            "session.execution.failed" => {
                self.active.remove(&session);
                if session == self.root {
                    update.failure = Some(error_text(data, "the run failed"));
                }
            }
            "session.execution.interrupted" => {
                self.active.remove(&session);
                if session == self.root {
                    update.failure = Some("the run was interrupted".into());
                }
            }
            "session.inbox.enqueued" => {
                if let Some(id) = str_field(data, "inboxID") {
                    self.pending_inbox.insert(id);
                }
            }
            "session.inbox.delivered" => {
                if let Some(id) = str_field(data, "inboxID") {
                    self.pending_inbox.remove(&id);
                }
            }
            "session.tool.input.started" => {
                if let (Some(id), Some(name)) = (str_field(data, "id"), str_field(data, "name")) {
                    self.names.insert(id, name);
                }
            }
            "session.tool.called" => {
                let id = str_field(data, "id").unwrap_or_default();
                let name = self
                    .names
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| "tool".into());
                let summary = data.get("input").map(input_summary).unwrap_or_default();
                let tool = ToolActivity {
                    id,
                    name,
                    summary: ToolActivity::preview(&summary),
                    status: ToolStatus::Running,
                    output: None,
                    run: None,
                    position: 0,
                    question: None,
                };
                update.events = self.route(&session, AgentEvent::ToolStarted(tool));
            }
            "session.tool.progress" => {
                // A call's metadata names the session it started (a sub-agent), before it finishes.
                let call = str_field(data, "id").unwrap_or_default();
                if let Some(child) = data.pointer("/metadata/sessionID").and_then(Value::as_str)
                    && child != session
                    && !self.children.contains_key(child)
                {
                    update.events = self.link(child.to_string(), call);
                }
            }
            "session.tool.success" | "session.tool.failed" => {
                let failed = kind == "session.tool.failed";
                let output = if failed {
                    data.get("error")
                        .map(|error| error_text(data, &error.to_string()))
                } else {
                    content_text(data.get("content"))
                };
                let event = AgentEvent::ToolFinished {
                    id: str_field(data, "id").unwrap_or_default(),
                    status: if failed {
                        ToolStatus::Failed
                    } else {
                        ToolStatus::Done
                    },
                    output: output.filter(|text| !text.is_empty()),
                };
                update.events = self.route(&session, event);
            }
            "session.text.delta" => {
                let delta = str_field(data, "delta").unwrap_or_default();
                if !delta.is_empty() {
                    self.streamed.insert(text_key(data));
                    update.events = self.route(&session, AgentEvent::Text(delta));
                }
            }
            "session.text.ended" => {
                let text = str_field(data, "text").unwrap_or_default();
                if session == self.root {
                    self.answer.push_str(&text);
                }
                // Deltas already carried this text; the final part is only shown when none came.
                if !text.trim().is_empty() && !self.streamed.contains(&text_key(data)) {
                    update.events = self.route(&session, AgentEvent::Text(text));
                }
            }
            "form.created" => {
                let form = data.get("form").unwrap_or(&Value::Null);
                if let Some((call, question)) = form::question_from_form(form) {
                    let session = str_field(form, "sessionID").unwrap_or_default();
                    update.question = Some((session.clone(), question.id.clone()));
                    update.events = self.route(
                        &session,
                        AgentEvent::Question {
                            tool: call,
                            question,
                        },
                    );
                }
            }
            "permission.asked" => {
                if let Some(id) = str_field(data, "id") {
                    update.permission = Some((session, id));
                }
            }
            _ => {}
        }
        update
    }

    /// Sends an event to the root run, or into the sub-agent run that owns its session. Events of a
    /// session whose call is not known yet are held until it is.
    fn route(&mut self, session: &str, event: AgentEvent) -> Vec<AgentEvent> {
        if session.is_empty() || session == self.root {
            return vec![event];
        }
        match self.children.get(session) {
            Some(call) => vec![nested(call, event)],
            None => {
                self.orphans
                    .entry(session.to_string())
                    .or_default()
                    .push(event);
                Vec::new()
            }
        }
    }

    /// Records that `child` runs under `call`, and returns the events it sent before the link.
    fn link(&mut self, child: String, call: String) -> Vec<AgentEvent> {
        let held = self.orphans.remove(&child).unwrap_or_default();
        self.children.insert(child, call.clone());
        held.into_iter().map(|event| nested(&call, event)).collect()
    }
}

pub(super) fn nested(parent: &str, event: AgentEvent) -> AgentEvent {
    AgentEvent::Nested {
        parent: parent.to_string(),
        event: Box::new(event),
    }
}

/// Deltas and the final text of one text part share an assistant message and an ordinal.
fn text_key(data: &Value) -> String {
    format!(
        "{}#{}",
        str_field(data, "assistantMessageID").unwrap_or_default(),
        data.get("ordinal").and_then(Value::as_u64).unwrap_or(0)
    )
}

pub(super) fn str_field(value: &Value, name: &str) -> Option<String> {
    value.get(name).and_then(Value::as_str).map(str::to_string)
}

/// Text blocks of a tool result, clipped the same way as the CLI stream.
fn content_text(content: Option<&Value>) -> Option<String> {
    let blocks = content?.as_array()?;
    let text: Vec<&str> = blocks
        .iter()
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect();
    Some(ToolActivity::preview(text.join("\n").trim()))
}

/// The message of a failure: `error.message` when present, otherwise the raw value, else `fallback`.
fn error_text(data: &Value, fallback: &str) -> String {
    let error = data.get("error");
    let text = error
        .and_then(|error| error.get("message").and_then(Value::as_str))
        .or_else(|| error.and_then(Value::as_str))
        .map(str::to_string)
        .or_else(|| error.filter(|error| !error.is_null()).map(Value::to_string));
    ToolActivity::preview(text.as_deref().unwrap_or(fallback))
}
