//! The chats linked to a task, with the status each one has. Pure: the server reads the stored
//! conversations; this module decides which belong to a task and what state each is in.

use serde::{Deserialize, Serialize};

use crate::{ChatSession, RUN_FAILED_PREFIX, TaskCost};

/// Where a chat stands, from its last turn. A turn still writing is `running`; a turn the run
/// settled with an error is `failed`; any other settled turn is `finished`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskChatStatus {
    Running,
    Finished,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskChat {
    pub id: String,
    pub title: String,
    pub status: TaskChatStatus,
    pub updated_at: String,
    pub agent: String,
    pub turn_count: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskChats {
    #[serde(default)]
    pub chats: Vec<TaskChat>,
    /// Additive estimate of the task's settled turns (#376). Absent when no turn was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<TaskCost>,
}

impl TaskChatStatus {
    pub fn of(session: &ChatSession) -> Self {
        match session.turns.last() {
            Some(turn) if turn.pending => Self::Running,
            Some(turn)
                if turn
                    .messages
                    .first()
                    .is_some_and(|message| message.starts_with(RUN_FAILED_PREFIX)) =>
            {
                Self::Failed
            }
            _ => Self::Finished,
        }
    }
}

/// The chats whose `task_key` is `task_key`, newest first (the order `sessions` is given in).
pub fn chats_for_task(sessions: &[ChatSession], task_key: &str) -> TaskChats {
    let chats = sessions
        .iter()
        .filter(|session| session.task_key == task_key)
        .map(|session| TaskChat {
            id: session.id.clone(),
            title: session.title.clone(),
            status: TaskChatStatus::of(session),
            updated_at: session.updated_at.clone(),
            agent: session.agent.clone(),
            turn_count: session.turns.len(),
        })
        .collect();
    TaskChats { chats, cost: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChatTurn, TrustMode};

    const FIXTURE: &str = include_str!("../../../../fixtures/contracts/task-chats.json");

    fn session(id: &str, task: &str, pending: bool, message: &str) -> ChatSession {
        ChatSession {
            id: id.into(),
            title: format!("chat {id}"),
            created_at: "2026-11-30T10:00:00Z".into(),
            updated_at: "2026-11-30T10:00:00Z".into(),
            task_key: task.into(),
            agent: "claude".into(),
            trust: TrustMode::default(),
            turns: vec![ChatTurn {
                prompt: "p".into(),
                agent_session: String::new(),
                messages: vec![message.into()],
                patches: Vec::new(),
                narrative: None,
                created_at: "2026-11-30T10:00:00Z".into(),
                pending,
                tools: Vec::new(),
                attachments: Vec::new(),
                context: None,
                model: None,
                usage: None,
                started_at: None,
                ended_at: None,
                cost: None,
            }],
        }
    }

    #[test]
    fn status_follows_the_last_turn() {
        assert_eq!(
            TaskChatStatus::of(&session("a", "t", true, "")),
            TaskChatStatus::Running
        );
        let failed = format!("{RUN_FAILED_PREFIX}boom");
        assert_eq!(
            TaskChatStatus::of(&session("a", "t", false, &failed)),
            TaskChatStatus::Failed
        );
        assert_eq!(
            TaskChatStatus::of(&session("a", "t", false, "done")),
            TaskChatStatus::Finished
        );
    }

    #[test]
    fn only_the_chats_of_the_task_are_listed() {
        let all = [
            session("a", "t1", false, "x"),
            session("b", "t2", true, ""),
            session("c", "t1", true, ""),
        ];
        let chats = chats_for_task(&all, "t1").chats;
        assert_eq!(
            chats.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["a", "c"]
        );
        assert!(chats_for_task(&all, "none").chats.is_empty());
    }

    #[test]
    fn shared_fixture_matches_the_wire_shape() {
        let parsed: TaskChats = serde_json::from_str(FIXTURE).expect("fixture");
        let states: Vec<_> = parsed.chats.iter().map(|chat| chat.status).collect();
        assert_eq!(
            states,
            [
                TaskChatStatus::Running,
                TaskChatStatus::Failed,
                TaskChatStatus::Finished
            ]
        );
        let back = serde_json::to_string(&parsed).expect("serialize");
        assert_eq!(
            serde_json::from_str::<TaskChats>(&back).expect("round trip"),
            parsed
        );
        let cost = parsed.cost.expect("a task estimate in the fixture");
        assert_eq!(cost.total.currency, "USD");
        assert_eq!((cost.priced_turns, cost.unpriced_turns), (3, 1));
        assert!((cost.total.amount - 0.0234).abs() < 1e-9);
    }
}
