//! One AI review run (#319, ADR-0066): select what of the change to send, ask the agent through the
//! Agent port, read and check its answer. No process of its own, no worktree, no file written, no
//! command: the agent is asked at `task` trust, the most restrictive mode the port has.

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

use crate::verify::StopRun;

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
        // The most restrictive trust the Agent port has: no file writes, no patches, no commands.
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
        Ok(Err(error)) => return Err(AiReviewError::AgentUnavailable(error.to_string())),
        Ok(Ok(response)) => response,
    };
    let parsed = parse_answer(&answer_text(&response.messages))?;
    let input = AssembleInput {
        files: run.files,
        selection: &selection,
        budget: &run.budget,
        rule_rates: run.rule_rates,
    };
    Ok(assemble(parsed, &input))
}
