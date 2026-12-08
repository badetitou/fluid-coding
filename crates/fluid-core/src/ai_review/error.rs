//! Typed failures of an AI review run (#319). Each is a state the tab shows, never a panic or an empty
//! answer: `failed` with `{ code, message }` (the shape every analysis problem has).

use serde_json::{Value, json};

use crate::{AnalysisState, PluginResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiReviewError {
    /// No agent could be resolved, or the agent failed to run the turn.
    AgentUnavailable(String),
    /// The run took longer than the budget allows.
    Timeout(u32),
    /// The change has nothing the agent can read (no diff lines).
    NoChanges,
    /// The agent answered, but no findings list could be read from the answer.
    UnparseableAnswer(String),
    /// The change is too large for the budget even for one file.
    BudgetExceeded(String),
    /// The reviewer stopped the run.
    Canceled,
    /// The agent offers no mode that sends its tool use through fluid's permission answers, so a
    /// read-only run cannot be enforced: refused before anything is sent.
    AgentNotConfinable,
}

impl AiReviewError {
    /// The stable code of the error, as the tab and the contract name it.
    pub fn code(&self) -> &'static str {
        match self {
            Self::AgentUnavailable(_) => "agent_unavailable",
            Self::Timeout(_) => "timeout",
            Self::NoChanges => "no_changes",
            Self::UnparseableAnswer(_) => "unparseable_answer",
            Self::BudgetExceeded(_) => "budget_exceeded",
            Self::Canceled => "canceled",
            Self::AgentNotConfinable => "agent_not_confinable",
        }
    }

    pub fn message(&self) -> String {
        match self {
            Self::AgentUnavailable(why) => format!("The agent could not run: {why}"),
            Self::Timeout(secs) => format!("The agent did not answer within {secs} seconds."),
            Self::NoChanges => "There are no changed lines to review (files that look like secrets are never sent).".into(),
            Self::UnparseableAnswer(why) => format!("The agent's answer could not be read: {why}"),
            Self::BudgetExceeded(why) => why.clone(),
            Self::Canceled => "The review was stopped.".into(),
            Self::AgentNotConfinable => "This agent cannot be confined for review; choose another agent in Settings → General. Nothing was sent.".into(),
        }
    }

    /// `{ code, message }`, the `data` of a `failed` result.
    pub fn problem(&self) -> Value {
        json!({ "code": self.code(), "message": self.message() })
    }

    /// The typed analysis state the tab shows for this error.
    pub fn into_result(self) -> PluginResult {
        PluginResult {
            state: AnalysisState::Failed,
            data: self.problem(),
        }
    }
}

impl std::fmt::Display for AiReviewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for AiReviewError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_is_a_failed_state_with_its_code_and_a_message() {
        let all = [
            AiReviewError::AgentUnavailable("no agent".into()),
            AiReviewError::Timeout(30),
            AiReviewError::NoChanges,
            AiReviewError::UnparseableAnswer("no JSON".into()),
            AiReviewError::BudgetExceeded("too big".into()),
            AiReviewError::Canceled,
            AiReviewError::AgentNotConfinable,
        ];
        let codes: Vec<_> = all.iter().map(AiReviewError::code).collect();
        assert_eq!(
            codes,
            [
                "agent_unavailable",
                "timeout",
                "no_changes",
                "unparseable_answer",
                "budget_exceeded",
                "canceled",
                "agent_not_confinable"
            ]
        );
        for error in all {
            let result = error.clone().into_result();
            assert_eq!(result.state, AnalysisState::Failed);
            assert_eq!(result.data["code"], error.code());
            assert!(!result.data["message"].as_str().unwrap_or("").is_empty());
        }
    }
}
