//! `requests` (the main agent's `chat` spans) and `agentRequests` (a subagent's).

use std::collections::BTreeMap;

use super::super::model::TraceSpan;
use super::context::{Ctx, figure, prompt_i64, usd};
use super::error::CatError;
use super::prompts::{Prompts, plain_input};
use super::types::{CatAgentRequest, CatRequest};

pub(super) struct Requests {
    pub requests: Vec<CatRequest>,
    pub agent_requests: Vec<CatAgentRequest>,
}

/// A request's cost; `None` (null) when the span has no US-dollar cost, e.g. no model is known.
fn cost_of(span: &TraceSpan) -> Option<f64> {
    span.cost
        .as_ref()
        .filter(|cost| cost.currency.eq_ignore_ascii_case("USD"))
        .map(|_| usd(span))
}

pub(super) fn build(
    ctx: &Ctx,
    prompts: &Prompts,
    agent_at: &BTreeMap<usize, usize>,
) -> Result<Requests, CatError> {
    let mut out = Requests {
        requests: Vec::new(),
        agent_requests: Vec::new(),
    };
    for &index in &ctx.order {
        let Some(span) = ctx.span(index) else {
            continue;
        };
        let Some(tokens) = span.tokens.as_ref().filter(|_| span.operation == "chat") else {
            continue;
        };
        let start = ctx.time(span.start_ms)?;
        let prompt = ctx
            .tree
            .root
            .get(index)
            .and_then(|root| prompts.of_root.get(root))
            .copied();
        let prompt = prompt_i64(prompt)?;
        let figures = (
            figure(plain_input(tokens)),
            figure(tokens.output),
            figure(tokens.cache_read),
            figure(tokens.cache_write),
        );
        let cost = cost_of(span);
        let subagent = ctx
            .tree
            .agent
            .get(index)
            .copied()
            .flatten()
            .and_then(|owner| agent_at.get(&owner).copied());
        match subagent {
            Some(agent) => out.agent_requests.push(CatAgentRequest(
                start, agent, -1, figures.0, figures.1, figures.2, figures.3, cost, prompt,
            )),
            None => out.requests.push(CatRequest(
                start,
                ctx.session_of(index),
                prompt,
                figures.0,
                figures.1,
                figures.2,
                figures.3,
                cost,
            )),
        }
    }
    Ok(out)
}
