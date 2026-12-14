//! The fleet of `GET /api/now`: every chat session with where its agent run stands, so the client
//! shows parallel agents without loading a conversation. The run state comes from fluid-core.

use fluid_core::{ChatRunState, ChatSession, Cost, PatchProposal};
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
    /// The model requested for the last turn (possibly an alias, not confirmed by the provider); the
    /// provider name when no turn recorded one.
    pub model: String,
    /// `waiting` also covers a latest turn whose proposed patch is still pending review.
    pub run_state: ChatRunState,
    pub question_pending: bool,
    pub last_activity_at: String,
    /// Additive estimate of the last settled turn (#376), computed from the active price table.
    /// Absent when the turn has no recorded usage, no model or no known price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<Cost>,
}

/// One entry per session, in the order given (newest first from the store). `pending` holds the
/// patches not yet applied.
pub(super) fn fleet(sessions: &[ChatSession], pending: &[&PatchProposal]) -> Queue<FleetAgent> {
    let agents = sessions
        .iter()
        .map(|session| {
            let state = ChatRunState::of(session);
            let question_pending = state == ChatRunState::Waiting;
            let patch_pending = session.turns.last().is_some_and(|turn| {
                turn.patches
                    .iter()
                    .any(|proposed| pending.iter().any(|patch| patch.id == proposed.id))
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
                model: session
                    .turns
                    .last()
                    .and_then(|turn| turn.model.clone())
                    .unwrap_or_else(|| session.agent.clone()),
                run_state,
                question_pending,
                last_activity_at: session.updated_at.clone(),
                cost: session.turns.last().and_then(|turn| turn.cost.clone()),
            }
        })
        .collect();
    Queue::capped(agents, FLEET_ITEMS)
}

#[cfg(test)]
#[path = "now_fleet_tests.rs"]
mod tests;
