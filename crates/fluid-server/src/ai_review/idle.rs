//! What the AI review tab is told (#319): the idle and running states with their notice, and the ready
//! answer. The notice is where the privacy and confinement facts are worded for the reviewer before the
//! click; ADR-0066 "AI review" says the same in full.

use fluid_core::{
    AnalysisError, AnalysisOutput, AnalysisState, OnDemandIdle, OnDemandLimit, PluginResult,
    ai_review::AiReviewBudget, plugins::result_shapes::PluginFindings,
};

use super::inputs::ReviewAgent;

/// What is true of the run and is not obvious: said before the click, with where the diff goes.
const CONFINEMENT: &str = "The agent runs in an empty directory with a reduced environment, but its own tools can still read files you can read and your own agent allow-rules apply.";

/// What the tab knows about the agent before the click.
pub(super) enum Agent<'a> {
    /// Resolved, and not known to be refused.
    Ready(&'a ReviewAgent),
    /// A run was refused for it (`agent_not_confinable`) and nothing about it changed since.
    NotConfinable(&'a ReviewAgent),
    /// No agent could be resolved.
    Missing(&'a str),
}

fn limits(budget: &AiReviewBudget) -> Vec<OnDemandLimit> {
    let limit = |label: &str, value: String| OnDemandLimit {
        label: label.into(),
        value,
    };
    vec![
        limit("Files", budget.max_files.to_string()),
        limit("Diff", format!("{} KiB", budget.max_diff_bytes / 1024)),
        limit("Timeout", format!("{} s", budget.timeout_secs)),
        limit("Findings", budget.max_findings.to_string()),
    ]
}

/// `idle` or `running`, with the agent name (none disables the Run button), the notice and the bounds.
pub(super) fn waiting(
    budget: &AiReviewBudget,
    running: bool,
    agent: Agent<'_>,
) -> Result<AnalysisOutput, AnalysisError> {
    let (name, notice) = match agent {
        Agent::Ready(agent) => {
            let label = agent.port.manifest().label;
            let notice = format!(
                "This sends the diff of the changed files (secret-looking files are left out) to {label}. {CONFINEMENT}"
            );
            (Some(label), notice)
        }
        Agent::NotConfinable(agent) => {
            let label = agent.port.manifest().label;
            let notice = format!(
                "{label} cannot be confined for review (it has no mode that asks before it acts), so nothing is sent. Choose another agent in Settings → General."
            );
            (None, notice)
        }
        Agent::Missing(why) => (
            None,
            format!("No agent can run, so the review cannot start: {why}"),
        ),
    };
    let idle = OnDemandIdle {
        agent: name,
        notice,
        limits: limits(budget),
    };
    let data = serde_json::to_value(idle).map_err(|error| AnalysisError::Internal {
        code: None,
        message: format!("the AI review state could not be written: {error}"),
    })?;
    let state = if running {
        AnalysisState::Running
    } else {
        AnalysisState::Idle
    };
    Ok(AnalysisOutput::Plugin(Box::new(PluginResult {
        state,
        data,
    })))
}

pub(super) fn ready(answer: &PluginFindings) -> Result<AnalysisOutput, AnalysisError> {
    let data = serde_json::to_value(answer).map_err(|error| AnalysisError::Internal {
        code: None,
        message: format!("the AI review answer could not be written: {error}"),
    })?;
    Ok(AnalysisOutput::Plugin(Box::new(PluginResult {
        state: AnalysisState::Ready,
        data,
    })))
}
