//! `calls`, `tools`, `details`, `agents`, `callAgents` and the failure lists, all from
//! `execute_tool` spans (and the nested `invoke_agent` spans that own some of them).

use std::collections::BTreeMap;

use super::super::model::TraceSpan;
use super::super::transcript::TRANSCRIPT_SOURCE;
use super::super::transcript_timing::{TIMING_ATTRIBUTE, TIMING_NO_END, TIMING_RECORDED};
use super::context::{Ctx, index_i64, prompt_i64, tenths};
use super::error::CatError;
use super::kind::{attribute, kind_of};
use super::prompts::Prompts;
use super::types::CatAgent;

const FLAG_SUBAGENT: i64 = 1;
const FLAG_FAILED: i64 = 2;
const FLAG_NO_END: i64 = 4;
const ERROR_MESSAGE: &str = "error.message";
const AGENT_ID_CHARS: usize = 200;

#[derive(Default)]
pub(super) struct Calls {
    pub flat: Vec<i64>,
    pub tools: Vec<String>,
    pub details: Vec<String>,
    pub agents: Vec<CatAgent>,
    /// Index in `agents` of each nested `invoke_agent` span, by span index.
    pub agent_at: BTreeMap<usize, usize>,
    pub call_agents: Vec<usize>,
    pub fail_classes: Vec<String>,
    pub fails: Vec<usize>,
    pub fail_pats: Vec<String>,
    pub fail_msgs: Vec<String>,
}

/// Strings kept once, named by their index.
#[derive(Default)]
struct Interner {
    items: Vec<String>,
    index: BTreeMap<String, usize>,
}

impl Interner {
    fn intern(&mut self, text: &str) -> usize {
        if let Some(&found) = self.index.get(text) {
            return found;
        }
        let at = self.items.len();
        self.items.push(text.to_string());
        self.index.insert(text.to_string(), at);
        at
    }
}

/// A call has a real time when a provider recorded it (no `fluid.timing`, not rebuilt from the
/// transcript) or when its transcript time is `recorded`. Re-timed transcript calls and `no-end`
/// calls do not count.
fn has_real_time(span: &TraceSpan) -> bool {
    match attribute(span, TIMING_ATTRIBUTE).map(|a| a.value.as_str()) {
        Some(TIMING_RECORDED) => true,
        Some(TIMING_NO_END) => false,
        _ => attribute(span, TRANSCRIPT_SOURCE).is_none(),
    }
}

pub(super) fn has_real_timing(spans: &[TraceSpan]) -> bool {
    spans
        .iter()
        .any(|span| span.operation == "execute_tool" && has_real_time(span))
}

fn tool_name(span: &TraceSpan) -> &str {
    span.tool_name
        .as_deref()
        .filter(|name| !name.is_empty())
        .unwrap_or(span.name.as_str())
}

/// The agent id CAT accepts: `[\w.-]{1,200}`.
fn agent_id(span: &TraceSpan, position: usize) -> String {
    let id: String = span
        .span_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .take(AGENT_ID_CHARS)
        .collect();
    if id.is_empty() {
        format!("agent-{position}")
    } else {
        id
    }
}

pub(super) fn build(ctx: &Ctx, prompts: &Prompts) -> Result<Calls, CatError> {
    let mut out = Calls::default();
    for &index in &ctx.order {
        let Some(span) = ctx.span(index) else {
            continue;
        };
        if span.operation == "invoke_agent" && !ctx.tree.is_root(index) {
            out.agent_at.insert(index, out.agents.len());
            out.agents.push(CatAgent(
                ctx.session_of(index),
                -1,
                agent_id(span, out.agents.len()),
            ));
        }
    }
    let mut tools = Interner::default();
    let mut details = Interner::default();
    details.intern("");
    let (mut classes, mut pats, mut msgs) = (
        Interner::default(),
        Interner::default(),
        Interner::default(),
    );
    for &index in &ctx.order {
        let Some(span) = ctx.span(index) else {
            continue;
        };
        if span.operation != "execute_tool" {
            continue;
        }
        let call = out.call_agents.len();
        let owner = ctx.tree.agent.get(index).copied().flatten();
        let mut flags = 0;
        if owner.is_some() {
            flags |= FLAG_SUBAGENT;
        }
        let error = span.error_type.as_deref().filter(|e| !e.is_empty());
        if error.is_some() {
            flags |= FLAG_FAILED;
        }
        if attribute(span, TIMING_ATTRIBUTE).is_some_and(|a| a.value == TIMING_NO_END) {
            flags |= FLAG_NO_END;
        }
        let name = tool_name(span);
        let prompt = ctx
            .tree
            .root
            .get(index)
            .and_then(|root| prompts.of_root.get(root))
            .copied();
        let prompt = prompt_i64(prompt)?;
        out.flat.extend([
            ctx.call_start(span.start_ms)?,
            tenths(span.duration_ms)?,
            kind_of(span, name),
            index_i64(ctx.session_of(index), "session")?,
            flags,
            index_i64(tools.intern(name), "tool")?,
            0,
            prompt,
        ]);
        out.call_agents.push(
            owner
                .and_then(|a| out.agent_at.get(&a))
                .map_or(0, |&k| k + 1),
        );
        if let Some(error) = error {
            let message = attribute(span, ERROR_MESSAGE)
                .map(|a| a.value.as_str())
                .filter(|m| !m.is_empty())
                .unwrap_or(error);
            out.fails.extend([
                call,
                classes.intern(error),
                pats.intern(error),
                msgs.intern(message),
            ]);
        }
    }
    out.tools = tools.items;
    out.details = details.items;
    out.fail_classes = classes.items;
    out.fail_pats = pats.items;
    out.fail_msgs = msgs.items;
    Ok(out)
}
