//! The fleet of `GET /api/now`: every chat session with where its agent run stands, so the client
//! shows parallel agents without loading a conversation. The run state comes from fluid-core.

use std::collections::BTreeSet;

use fluid_core::{ChatRunState, ChatSession, PatchProposal};
use serde::Serialize;

use super::now_types::Queue;

/// The fleet list is capped; `count` still carries the full number of sessions.
pub(super) const FLEET_ITEMS: usize = 50;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FleetAgent {
    pub session_id: String,
    pub task_key: String,
    pub title: String,
    /// The agent the conversation runs on (the session records no finer model name).
    pub model: String,
    /// `waiting` also covers a latest turn whose proposed patch is still pending review.
    pub run_state: ChatRunState,
    pub question_pending: bool,
    pub last_activity_at: String,
}

/// One entry per session, in the order given (newest first from the store).
pub(super) fn fleet(
    sessions: &[ChatSession],
    pending: &[&PatchProposal],
    applied: &BTreeSet<String>,
) -> Queue<FleetAgent> {
    let agents = sessions
        .iter()
        .map(|session| {
            let state = ChatRunState::of(session);
            let question_pending = state == ChatRunState::Waiting;
            let patch_pending = session.turns.last().is_some_and(|turn| {
                turn.patches.iter().any(|proposed| {
                    !applied.contains(&proposed.id)
                        && pending.iter().any(|patch| patch.id == proposed.id)
                })
            });
            let run_state = if state == ChatRunState::Idle && patch_pending {
                ChatRunState::Waiting
            } else {
                state
            };
            FleetAgent {
                session_id: session.id.clone(),
                task_key: session.task_key.clone(),
                title: session.title.clone(),
                model: session.agent.clone(),
                run_state,
                question_pending,
                last_activity_at: session.updated_at.clone(),
            }
        })
        .collect();
    Queue::capped(agents, FLEET_ITEMS)
}
