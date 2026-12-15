//! Spans rebuilt from a stored chat transcript, for runs that exported no telemetry.
//!
//! Only opencode exports OTLP spans, and its span ids never name the chat they belong to, so most
//! runs have no trace. Every chat turn still records the tool calls the agent made, sub-agents
//! included, in the order they happened. This turns that record into the same span tree the graph
//! reads: one `chat` span per turn, one `execute_tool` span per call, and a nested `invoke_agent`
//! span per sub-agent with its own calls under it. The transcript holds no timing, so spans get
//! increasing synthetic start times and a zero duration: order is real, durations are not invented.

use crate::sessions::{ChatSession, ToolActivity, ToolStatus};

use super::model::{SpanAttribute, TraceSpan};

/// Marks a span rebuilt from the transcript, so a reader can tell it from recorded telemetry.
pub const TRANSCRIPT_SOURCE: &str = "fluid.source";
const LABEL_CHARS: usize = 80;
const CONTENT_CHARS: usize = 400;

/// The spans of every turn of `chat`, in transcript order. Empty when no turn recorded anything.
pub fn transcript_spans(chat: &ChatSession) -> Vec<TraceSpan> {
    let mut builder = SpanBuilder {
        chat,
        prefix: id_prefix(&chat.id),
        clock: 0,
        spans: Vec::new(),
    };
    for (index, turn) in chat.turns.iter().enumerate() {
        let label = clip(turn.prompt.trim(), LABEL_CHARS);
        let label = if label.is_empty() {
            format!("Turn {}", index + 1)
        } else {
            label
        };
        let id = builder.push(None, "chat", label, None);
        builder.tools(&id, &turn.tools);
    }
    builder.spans
}

struct SpanBuilder<'a> {
    chat: &'a ChatSession,
    /// Span ids are `<chat>-t<n>`: the transcript only grows, so an id stays the same across
    /// polls, and it passes the analysis route's id check when a batch is expanded.
    prefix: String,
    clock: i64,
    spans: Vec<TraceSpan>,
}

impl SpanBuilder<'_> {
    fn tools(&mut self, parent: &str, tools: &[ToolActivity]) {
        for (index, tool) in tools.iter().enumerate() {
            let call = if tool.id.trim().is_empty() {
                format!("call-{}", index + 1)
            } else {
                tool.id.clone()
            };
            let content =
                (!tool.summary.trim().is_empty()).then(|| clip(&tool.summary, CONTENT_CHARS));
            if is_subagent(tool) {
                let label = if tool.summary.trim().is_empty() {
                    tool.name.clone()
                } else {
                    format!("{} · {}", tool.name, clip(tool.summary.trim(), LABEL_CHARS))
                };
                let id = self.push(Some(parent), "invoke_agent", label, content);
                if let Some(span) = self.spans.last_mut() {
                    // Lets a provider's own span for this sub-agent borrow the transcript's label.
                    span.tool_call_id = Some(call.clone());
                }
                self.mark_failed(tool);
                if let Some(run) = &tool.run {
                    self.tools(&id, &run.tools);
                }
                continue;
            }
            self.push(Some(parent), "execute_tool", tool.name.clone(), content);
            if let Some(span) = self.spans.last_mut() {
                span.tool_name = Some(tool.name.clone());
                span.tool_call_id = Some(call);
            }
            self.mark_failed(tool);
        }
    }

    fn push(
        &mut self,
        parent: Option<&str>,
        operation: &str,
        name: String,
        content: Option<String>,
    ) -> String {
        self.clock = self.clock.saturating_add(1);
        let id = format!("{}-t{}", self.prefix, self.clock);
        self.spans.push(TraceSpan {
            span_id: id.clone(),
            parent_span_id: parent.map(str::to_string),
            trace_id: self.chat.id.clone(),
            conversation_id: Some(self.chat.id.clone()),
            session_id: Some(self.chat.id.clone()),
            operation: operation.to_string(),
            name,
            agent_name: Some(self.chat.agent.clone()),
            provider_name: Some(self.chat.agent.clone()),
            start_ms: self.clock,
            end_ms: self.clock,
            duration_ms: 0,
            tokens: None,
            error_type: None,
            tool_name: None,
            tool_call_id: None,
            content_ref: content,
            attributes: vec![SpanAttribute {
                key: TRANSCRIPT_SOURCE.into(),
                value: "transcript".into(),
            }],
            ..Default::default()
        });
        id
    }

    fn mark_failed(&mut self, tool: &ToolActivity) {
        if tool.status == ToolStatus::Failed {
            if let Some(span) = self.spans.last_mut() {
                span.error_type = Some("tool_error".into());
            }
        }
    }
}

/// Claude's `Task`/`Agent` tools and opencode's `task`/`subagent` start a sub-agent; a call that
/// carries a nested run is one whatever its name.
fn is_subagent(tool: &ToolActivity) -> bool {
    tool.run.is_some()
        || matches!(
            tool.name.to_ascii_lowercase().as_str(),
            "task" | "agent" | "subagent"
        )
}

/// Keeps the id characters the analysis route accepts, short enough to leave room for `-t<n>`.
fn id_prefix(chat_id: &str) -> String {
    let safe: String = chat_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(60)
        .collect();
    if safe.is_empty() { "chat".into() } else { safe }
}

fn clip(text: &str, max: usize) -> String {
    let first_line = text.lines().next().unwrap_or_default();
    if first_line.chars().count() <= max && first_line.len() == text.len() {
        return first_line.to_string();
    }
    let head: String = first_line.chars().take(max).collect();
    format!("{head}…")
}
