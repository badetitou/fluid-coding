//! SessionTrace to the coding-agent-timeline (CAT) data, version 2, as `docs/contracts/cat-timeline.md`
//! specifies (ADR-0086). Pure: no I/O, no async, no clock (`built` comes in through [`CatOptions`]),
//! no panic, and the same trace always gives the same dataset. Not served yet (#416).

mod calls;
mod context;
mod error;
mod kind;
mod prompts;
mod requests;
mod sessions;
mod tree;
mod types;

#[cfg(test)]
mod invariants;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_fixture;
#[cfg(test)]
mod tests_review;
#[cfg(test)]
mod tests_rules;

pub use error::CatError;
pub use types::{
    CAT_VERSION, CatAgent, CatAgentRequest, CatDataset, CatKind, CatOptions, CatPrompt, CatRequest,
    CatSession,
};

use std::collections::BTreeMap;

use super::model::SessionTrace;
use context::Ctx;
use tree::Tree;

/// Maps `trace` to CAT's dataset.
///
/// Errors: [`CatError::NoSpans`] without a span or a session, [`CatError::NoTiming`] when no tool
/// call has a real time, [`CatError::OutOfRange`] for a time or duration CAT cannot hold.
pub fn cat_dataset(trace: &SessionTrace, opts: &CatOptions) -> Result<CatDataset, CatError> {
    if trace.spans.is_empty() {
        return Err(CatError::NoSpans);
    }
    let tree = Tree::build(&trace.spans);
    let lanes = sessions::assign(trace, &tree).ok_or(CatError::NoSpans)?;
    if !calls::has_real_timing(&trace.spans) {
        return Err(CatError::NoTiming);
    }
    let ctx = Ctx::new(&trace.spans, tree, sessions::output_indexes(&lanes))?;
    let prompts = prompts::build(&ctx, lanes.kept.len())?;
    let sessions = sessions::build(&ctx, trace, &lanes, &prompts.session_costs)?;
    let calls = calls::build(&ctx, &prompts)?;
    let requests = requests::build(&ctx, &prompts, &calls.agent_at)?;
    Ok(CatDataset {
        v: CAT_VERSION,
        t0: ctx.t0,
        built: opts.built.clone(),
        kinds: kind::kinds(),
        projects: vec![opts.project.clone()],
        sessions,
        prompts: prompts.list,
        tools: calls.tools,
        details: calls.details,
        calls: calls.flat,
        agents: calls.agents,
        call_agents: calls.call_agents,
        requests: requests.requests,
        agent_requests: requests.agent_requests,
        fail_classes: calls.fail_classes,
        fails: calls.fails,
        fail_pats: calls.fail_pats,
        fail_msgs: calls.fail_msgs,
        compactions: Vec::new(),
        api_errors: Vec::new(),
        repos: Vec::new(),
        repo_projects: Vec::new(),
        commit_urls: BTreeMap::new(),
        commits: Vec::new(),
        prs: Vec::new(),
        releases: Vec::new(),
        plugins: BTreeMap::new(),
    })
}
