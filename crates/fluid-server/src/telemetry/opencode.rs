//! Nests opencode sub-agents. opencode runs a sub-agent in a session of its own inside the same
//! trace, and the spans in between (`Session.prompt`…) are internal and dropped by `normalize`, so
//! the child session's steps arrive as roots with nothing tying them to the call that started them.
//!
//! The run's own session is the one its first span belongs to. Each other session, in the order it
//! started, is matched with the latest earlier `subagent`/`task` call of the run not matched yet.
//! That call becomes the sub-agent (`invoke_agent`, spanning the child's work) and the child's
//! roots move under it. A child with no call before it stays where it was.
//!
//! # Mapping (ADR-0085 point 7)
//!
//! The renames and drops of opencode's own spans are in `normalize.rs`; this adds one more:
//!
//! | opencode                                            | Graph (GenAI convention)                        |
//! |-----------------------------------------------------|-------------------------------------------------|
//! | `subagent` / `task` tool call matched with a child session | `invoke_agent`, ending when the child ends |
//! | child session's root spans                          | children of that `invoke_agent`                 |
//!
//! Dropped: nothing. An unmatched child session stays as roots.

use std::collections::{BTreeMap, BTreeSet};

use fluid_core::session_graph::TraceSpan;

use super::is_opencode;

const SUBAGENT_TOOLS: [&str; 2] = ["subagent", "task"];

pub(crate) fn nest_opencode_subagents(mut spans: Vec<TraceSpan>) -> Vec<TraceSpan> {
    let mut order: Vec<usize> = (0..spans.len())
        .filter(|&index| is_opencode(&spans[index]) && spans[index].session_id.is_some())
        .collect();
    order.sort_by_key(|&index| (spans[index].start_ms, spans[index].span_id.clone()));
    let Some(main) = order
        .first()
        .and_then(|&index| spans[index].session_id.clone())
    else {
        return spans;
    };
    // First start and last end of every other session.
    let mut children: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for &index in &order {
        let span = &spans[index];
        let Some(session) = span.session_id.as_deref().filter(|id| *id != main) else {
            continue;
        };
        let window = children
            .entry(session.to_string())
            .or_insert((span.start_ms, span.end_ms));
        window.0 = window.0.min(span.start_ms);
        window.1 = window.1.max(span.end_ms);
    }
    let mut starts: Vec<(i64, String)> = children
        .iter()
        .map(|(session, window)| (window.0, session.clone()))
        .collect();
    starts.sort();
    let calls: Vec<usize> = order
        .iter()
        .copied()
        .filter(|&index| {
            let span = &spans[index];
            span.operation == "execute_tool"
                && span
                    .tool_name
                    .as_deref()
                    .is_some_and(|name| SUBAGENT_TOOLS.contains(&name))
        })
        .collect();
    let mut used = BTreeSet::new();
    let mut owner: BTreeMap<String, String> = BTreeMap::new();
    for (start, session) in starts {
        let call = calls
            .iter()
            .rev()
            .find(|&&index| !used.contains(&index) && spans[index].start_ms <= start);
        let Some(&call) = call else { continue };
        used.insert(call);
        let end = children.get(&session).map_or(start, |window| window.1);
        let span = &mut spans[call];
        span.operation = "invoke_agent".into();
        span.end_ms = span.end_ms.max(end);
        span.duration_ms = u64::try_from(span.end_ms - span.start_ms).unwrap_or(0);
        owner.insert(session, span.span_id.clone());
    }
    let ids: BTreeSet<String> = spans.iter().map(|span| span.span_id.clone()).collect();
    for span in &mut spans {
        let orphan = span
            .parent_span_id
            .as_deref()
            .is_none_or(|parent| !ids.contains(parent));
        let parent = span.session_id.as_deref().and_then(|id| owner.get(id));
        if let (true, Some(parent)) = (orphan, parent) {
            span.parent_span_id = Some(parent.clone());
        }
    }
    spans
}
