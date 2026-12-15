//! Where the agent run of a conversation stands, as a list view shows it (the Board card pill, #207).
//! Pure: derived from the stored turns, so no view needs to load a whole conversation to show it.

use serde::{Deserialize, Serialize};

use crate::{ChatSession, RUN_FAILED_PREFIX, ToolActivity, ToolStatus};

/// `running`: the last turn is still being written. `waiting`: it is, and a tool call is asking the
/// user a question it waits on. `failed`: the run settled with an error. `idle`: anything else.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChatRunState {
    #[default]
    Idle,
    Running,
    Waiting,
    Failed,
}

impl ChatRunState {
    pub fn of(session: &ChatSession) -> Self {
        let Some(turn) = session.turns.last() else {
            return Self::Idle;
        };
        if turn.pending {
            return if asks_a_question(&turn.tools) {
                Self::Waiting
            } else {
                Self::Running
            };
        }
        let failed = turn
            .messages
            .first()
            .is_some_and(|message| message.starts_with(RUN_FAILED_PREFIX));
        if failed { Self::Failed } else { Self::Idle }
    }
}

/// True when a call still running carries a question, in the conversation or in a sub-agent's run.
fn asks_a_question(tools: &[ToolActivity]) -> bool {
    tools.iter().any(|tool| {
        (tool.status == ToolStatus::Running && tool.question.is_some())
            || tool
                .run
                .as_ref()
                .is_some_and(|run| asks_a_question(&run.tools))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentQuestion, AgentTranscript, ChatTurn, TrustMode};

    fn session(turns: Vec<ChatTurn>) -> ChatSession {
        ChatSession {
            id: "chat".into(),
            title: "Chat".into(),
            created_at: "2026-12-01T10:00:00Z".into(),
            updated_at: "2026-12-01T10:01:00Z".into(),
            task_key: "local:207".into(),
            agent: "fluid".into(),
            trust: TrustMode::Task,
            turns,
        }
    }

    fn turn(pending: bool, message: &str, tools: Vec<ToolActivity>) -> ChatTurn {
        ChatTurn {
            prompt: "Do it".into(),
            agent_session: String::new(),
            messages: vec![message.into()],
            patches: Vec::new(),
            narrative: None,
            created_at: "2026-12-01T10:01:00Z".into(),
            pending,
            tools,
            attachments: Vec::new(),
            context: None,
            model: None,
            usage: None,
            started_at: None,
            ended_at: None,
            cost: None,
        }
    }

    fn tool(status: ToolStatus, asks: bool) -> ToolActivity {
        ToolActivity {
            id: "t".into(),
            name: "question".into(),
            summary: String::new(),
            status,
            output: None,
            run: None,
            position: 0,
            question: asks.then(|| AgentQuestion {
                id: "q".into(),
                items: Vec::new(),
            }),
            at: None,
            ended_at: None,
        }
    }

    #[test]
    fn no_turn_is_idle() {
        assert_eq!(ChatRunState::of(&session(Vec::new())), ChatRunState::Idle);
    }

    #[test]
    fn a_pending_turn_runs_and_waits_while_a_question_is_open() {
        let plain = session(vec![turn(true, "", vec![tool(ToolStatus::Running, false)])]);
        assert_eq!(ChatRunState::of(&plain), ChatRunState::Running);
        let asking = session(vec![turn(true, "", vec![tool(ToolStatus::Running, true)])]);
        assert_eq!(ChatRunState::of(&asking), ChatRunState::Waiting);
        let answered = session(vec![turn(true, "", vec![tool(ToolStatus::Done, true)])]);
        assert_eq!(ChatRunState::of(&answered), ChatRunState::Running);
    }

    #[test]
    fn a_question_inside_a_sub_agent_also_waits() {
        let mut parent = tool(ToolStatus::Running, false);
        parent.run = Some(AgentTranscript {
            messages: Vec::new(),
            tools: vec![tool(ToolStatus::Running, true)],
            open: false,
        });
        let nested = session(vec![turn(true, "", vec![parent])]);
        assert_eq!(ChatRunState::of(&nested), ChatRunState::Waiting);
    }

    #[test]
    fn a_settled_turn_is_failed_only_when_the_run_failed() {
        let failed = format!("{RUN_FAILED_PREFIX}boom");
        assert_eq!(
            ChatRunState::of(&session(vec![turn(false, &failed, Vec::new())])),
            ChatRunState::Failed
        );
        assert_eq!(
            ChatRunState::of(&session(vec![
                turn(false, &failed, Vec::new()),
                turn(false, "done", Vec::new()),
            ])),
            ChatRunState::Idle
        );
    }
}
