//! Adapts Claude Code's trace to the graph (ADR-0027 subset). Claude exports one trace per prompt:
//!
//! ```text
//! claude_code.interaction (invoke_agent)
//! ├─ claude_code.llm_request (chat)            one per model call
//! └─ claude_code.tool (execute_tool, Read…)
//!    ├─ claude_code.tool.blocked_on_user       permission wait
//!    └─ claude_code.tool.execution             the call itself
//!       └─ claude_code.llm_request / tool      a sub-agent's work, when the tool is Agent/Task
//! ```
//!
//! The interaction and permission spans add nothing a reader needs and are dropped (their children
//! move up to their parent). A `tool.execution` with children is a sub-agent: it becomes a nested
//! `invoke_agent` in place of its tool call; a childless one is dropped. Unlike the per-span
//! `normalize`, this needs the whole set, since a span's role depends on its children.
//!
//! # Mapping (ADR-0085 point 7)
//!
//! Claude Code already exports GenAI attribute names, so values are read as is (see `otlp`); this
//! adapter only reshapes the tree and renames spans.
//!
//! | Claude Code                                      | Graph (GenAI convention)                          |
//! |--------------------------------------------------|---------------------------------------------------|
//! | `claude_code.interaction`                        | dropped; children move up to its parent           |
//! | `claude_code.llm_request` (`chat`)               | kept; named `LLM · <gen_ai.request.model>`        |
//! | `claude_code.tool` (`execute_tool`)              | kept; `gen_ai.tool.name`, `gen_ai.tool.call.id`   |
//! | `claude_code.tool.blocked_on_user`               | dropped; children move up                         |
//! | `claude_code.tool.execution`, with children      | `invoke_agent` replacing its parent tool call, named by the tool (`Agent` if unnamed) |
//! | `claude_code.tool.execution`, childless          | dropped                                           |
//! | `mcp__<server>__<tool>` tool name                | `mcp.server` / `mcp.tool` attributes (`normalize`) |
//!
//! Dropped: the interaction, permission-wait and childless execution spans, and a sub-agent's
//! original tool-call span (its id and call id move onto the `invoke_agent`). Token counts, models,
//! finish reasons and the like are not touched here. `TraceSpan.cost` stays `None`: it is derived
//! when a trace is served (ADR-0085 point 5 names a `fluid.cost.usd` attribute; the code uses the
//! typed field).

use std::collections::{BTreeMap, BTreeSet};

use fluid_core::session_graph::TraceSpan;

const SERVICE: &str = "claude-code";
const INTERACTION: &str = "claude_code.interaction";
const BLOCKED: &str = "claude_code.tool.blocked_on_user";
const EXECUTION: &str = "claude_code.tool.execution";
const LLM_REQUEST: &str = "claude_code.llm_request";

pub(crate) fn is_claude(span: &TraceSpan) -> bool {
    span.attributes
        .iter()
        .any(|attribute| attribute.key == "resource.service.name" && attribute.value == SERVICE)
}

pub(crate) fn adapt_claude(spans: Vec<TraceSpan>) -> Vec<TraceSpan> {
    if !spans.iter().any(is_claude) {
        return spans;
    }
    let by_id: BTreeMap<String, TraceSpan> = spans
        .iter()
        .map(|span| (span.span_id.clone(), span.clone()))
        .collect();
    let parents: BTreeSet<&str> = spans
        .iter()
        .filter_map(|span| span.parent_span_id.as_deref())
        .collect();
    // Tool calls replaced by the sub-agent they started.
    let mut replaced = BTreeSet::new();
    let mut dropped = BTreeSet::new();
    let mut subagents = BTreeMap::new();
    for span in spans.iter().filter(|span| is_claude(span)) {
        match span.name.as_str() {
            INTERACTION | BLOCKED => {
                dropped.insert(span.span_id.clone());
            }
            EXECUTION if parents.contains(span.span_id.as_str()) => {
                let tool = span.parent_span_id.as_deref().and_then(|id| by_id.get(id));
                if let Some(tool) = tool {
                    replaced.insert(tool.span_id.clone());
                }
                subagents.insert(span.span_id.clone(), tool.cloned());
            }
            EXECUTION => {
                dropped.insert(span.span_id.clone());
            }
            _ => {}
        }
    }
    let removed: BTreeSet<&String> = dropped.iter().chain(replaced.iter()).collect();
    let lift = |mut parent: Option<String>| {
        // Climb past removed spans; the depth bound keeps a malformed cycle from looping.
        for _ in 0..64 {
            match parent.as_ref() {
                Some(id) if removed.contains(id) => {
                    parent = by_id.get(id).and_then(|span| span.parent_span_id.clone());
                }
                _ => break,
            }
        }
        parent
    };
    spans
        .into_iter()
        .filter(|span| !removed.contains(&span.span_id))
        .map(|mut span| {
            span.parent_span_id = lift(span.parent_span_id.take());
            if let Some(tool) = subagents.get(&span.span_id) {
                become_subagent(&mut span, tool.as_ref());
            } else if is_claude(&span) && span.name == LLM_REQUEST {
                span.name = model_label(&span);
            }
            span
        })
        .collect()
}

fn become_subagent(span: &mut TraceSpan, tool: Option<&TraceSpan>) {
    span.operation = "invoke_agent".into();
    let tool_name = tool
        .and_then(|tool| tool.tool_name.clone())
        .unwrap_or_else(|| "Agent".into());
    span.name = tool_name;
    span.tool_call_id = tool
        .and_then(|tool| tool.tool_call_id.clone())
        .or(span.tool_call_id.take());
}

fn model_label(span: &TraceSpan) -> String {
    span.attributes
        .iter()
        .find(|attribute| attribute.key == "gen_ai.request.model" || attribute.key == "model")
        .map_or_else(
            || "LLM request".into(),
            |model| format!("LLM · {}", model.value),
        )
}
