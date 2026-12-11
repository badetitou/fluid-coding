//! One AI review run (#319, ADR-0066): select what of the change to send, ask the agent through the
//! Agent port, read and check its answer.
//!
//! What this run enforces, and what it does not. Enforced: the agent starts in an empty scratch directory
//! (no checkout, so no `.env`, no project settings, no MCP config to read or to pre-approve anything), with
//! an allowlisted environment (no server tokens); it is refused outright unless it offers a session mode
//! that sends its tool use through fluid's permission answers, and fluid answers those read-only; the
//! server itself writes nothing, runs no command, creates no worktree. Not enforced: the agent's own
//! tools are not path-checked by fluid, so they can still read any file the user can read by an absolute
//! path, user-level allow rules (for example in `~/.claude/settings.json`) still apply, and the diff goes
//! to whatever model the agent talks to.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use fluid_core::{
    AgentPort, AgentRequest, FileDiff, ReviewState, TrustMode,
    ai_review::{
        AiReviewBudget, AiReviewError, AssembleInput, SOURCE, assemble, build_prompt, parse_answer,
        select_diff,
    },
    plugins::result_shapes::PluginFindings,
};
use tokio_util::sync::CancellationToken;

use crate::{agents::NOT_CONFINABLE, verify::StopRun};

/// What one run needs. `conversation` names the agent run so a stop can find it.
pub(super) struct Run<'a> {
    pub(super) agent: Arc<dyn AgentPort>,
    pub(super) files: &'a [FileDiff],
    pub(super) review: Option<&'a ReviewState>,
    pub(super) budget: AiReviewBudget,
    pub(super) timeout: Duration,
    pub(super) rule_rates: &'a BTreeMap<String, f64>,
    pub(super) conversation: String,
    pub(super) cancel: CancellationToken,
}

/// Said with every failure of the agent turn: the likeliest cause of a login problem is the environment
/// the review gives it.
const MINIMAL_ENVIRONMENT: &str = "The review runs the agent with a minimal environment (HOME, USER, LOGNAME, LANG, TMPDIR, PATH); log in through the agent's own config (API-key, proxy and Bedrock environment variables are not passed).";

/// The agent's answer as one text: its messages, in order.
fn answer_text(messages: &[String]) -> String {
    messages.join("\n")
}

/// Runs the review. The agent turn is bounded by the timeout and by `cancel`; whichever ends it first,
/// the agent's own process is stopped before this returns.
pub(super) async fn review(run: Run<'_>) -> Result<PluginFindings, AiReviewError> {
    let selection = select_diff(run.files, run.review, &run.budget)?;
    let request = AgentRequest {
        conversation_id: Some(run.conversation.clone()),
        task_key: SOURCE.into(),
        prompt: build_prompt(&selection, run.budget.max_findings),
        // `task` never proposes patches; with `Workdir::Project` the access is read-only whatever the
        // trust. It is the trust that asks for no edit, not a sandbox (see the module doc).
        trust: TrustMode::Task,
        files: Vec::new(),
        brief: None,
        model: None,
        attachments: Vec::new(),
    };
    let _stop = StopRun(run.conversation.clone());
    let turn = tokio::select! {
        biased;
        () = run.cancel.cancelled() => return Err(AiReviewError::Canceled),
        turn = tokio::time::timeout(run.timeout, run.agent.run(&request)) => turn,
    };
    let response = match turn {
        Err(_) => return Err(AiReviewError::Timeout(run.budget.timeout_secs)),
        Ok(_) if run.cancel.is_cancelled() => return Err(AiReviewError::Canceled),
        Ok(Err(error)) if error.code == Some(NOT_CONFINABLE) => {
            return Err(AiReviewError::AgentNotConfinable);
        }
        Ok(Err(error)) => {
            return Err(AiReviewError::AgentUnavailable(format!(
                "{error}. {MINIMAL_ENVIRONMENT}"
            )));
        }
        Ok(Ok(response)) => response,
    };
    // The scan is bounded (256 KiB, a capped number of openers) but is CPU work: off the async workers.
    let text = answer_text(&response.messages);
    let parsed = tokio::task::spawn_blocking(move || parse_answer(&text))
        .await
        .map_err(|error| {
            AiReviewError::UnparseableAnswer(format!("reading the answer stopped: {error}"))
        })??;
    let input = AssembleInput {
        files: run.files,
        selection: &selection,
        budget: &run.budget,
        rule_rates: run.rule_rates,
    };
    Ok(assemble(parsed, &input))
}
