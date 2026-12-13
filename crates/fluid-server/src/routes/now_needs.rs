//! The "needs you" list of `GET /api/now`: every decision waiting on the user in one list, ordered
//! on the server so the client opens on the first item and never sorts or joins (Home rework).
//!
//! Order: the item that unblocks the most agents first, then the oldest, then a fixed tie-break.
//! A `failed` run is not an item: the failure is on the fleet entry, and a patch it left behind
//! still shows as a pending patch (it is just not counted as blocking that failed agent).

use std::cmp::Reverse;

use fluid_core::{
    ChatRunState, ChatSession, PatchProposal, Task, TaskStatus, ToolActivity, ToolStatus,
};
use serde::Serialize;

use super::now_types::Queue;

/// The list is capped; `count` still carries the full number of items.
pub(super) const NEEDS_YOU_ITEMS: usize = 20;

/// One decision waiting on the user. `unblocks` is how many agent sessions it holds up; `since`
/// is when it started waiting (RFC 3339), absent when the source did not record it.
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum NeedsYouItem {
    #[serde(rename_all = "camelCase")]
    Question {
        session_id: String,
        task_key: String,
        title: String,
        question: String,
        unblocks: usize,
        since: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Patch {
        patch_id: String,
        task_key: String,
        summary: String,
        file_count: usize,
        unblocks: usize,
        since: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    TaskInReview {
        task_key: String,
        title: String,
        unblocks: usize,
        since: Option<String>,
    },
}

impl NeedsYouItem {
    fn unblocks(&self) -> usize {
        match self {
            Self::Question { unblocks, .. }
            | Self::Patch { unblocks, .. }
            | Self::TaskInReview { unblocks, .. } => *unblocks,
        }
    }

    fn since(&self) -> Option<&str> {
        match self {
            Self::Question { since, .. }
            | Self::Patch { since, .. }
            | Self::TaskInReview { since, .. } => since.as_deref(),
        }
    }

    /// Tie-break when count and age are equal: questions, then patches, then reviews; then id.
    fn tie(&self) -> (u8, &str) {
        match self {
            Self::Question { session_id, .. } => (0, session_id),
            Self::Patch { patch_id, .. } => (1, patch_id),
            Self::TaskInReview { task_key, .. } => (2, task_key),
        }
    }
}

/// Most unblocked first, then oldest (an item with no date after dated ones), then the tie-break.
pub(super) fn order(items: &mut [NeedsYouItem]) {
    items.sort_by(|a, b| {
        let key = |item: &NeedsYouItem| (Reverse(item.unblocks()), item.since().is_none());
        key(a)
            .cmp(&key(b))
            .then_with(|| a.since().cmp(&b.since()))
            .then_with(|| a.tie().cmp(&b.tie()))
    });
}

/// The ordered list. `pending` holds the patches not yet applied; `tasks` the whole task set.
pub(super) fn needs_you(
    sessions: &[ChatSession],
    pending: &[&PatchProposal],
    tasks: &[Task],
) -> Queue<NeedsYouItem> {
    let mut items = Vec::new();
    for session in sessions {
        if let Some((question, since)) = open_question(session) {
            items.push(NeedsYouItem::Question {
                session_id: session.id.clone(),
                task_key: session.task_key.clone(),
                title: session.title.clone(),
                question,
                unblocks: 1,
                since,
            });
        }
    }
    for patch in pending {
        let owners: Vec<&ChatSession> = sessions
            .iter()
            .filter(|session| proposed_by(session, patch))
            .collect();
        let unblocks = owners
            .iter()
            .filter(|session| ChatRunState::of(session) != ChatRunState::Failed)
            .count();
        items.push(NeedsYouItem::Patch {
            patch_id: patch.id.clone(),
            task_key: patch.task_key.clone(),
            summary: patch.summary.clone(),
            file_count: patch.files.len(),
            unblocks,
            since: owners
                .iter()
                .filter_map(|session| session.turns.last())
                .map(|turn| turn.created_at.clone())
                .min(),
        });
    }
    for task in tasks.iter().filter(|t| t.status == TaskStatus::InReview) {
        let unblocks = sessions
            .iter()
            .filter(|session| session.task_key == task.key)
            .filter(|session| {
                matches!(
                    ChatRunState::of(session),
                    ChatRunState::Running | ChatRunState::Waiting
                )
            })
            .count();
        items.push(NeedsYouItem::TaskInReview {
            task_key: task.key.clone(),
            title: task.title.clone(),
            unblocks,
            since: Some(task.updated_at.clone()),
        });
    }
    order(&mut items);
    Queue::capped(items, NEEDS_YOU_ITEMS)
}

fn proposed_by(session: &ChatSession, patch: &PatchProposal) -> bool {
    session
        .turns
        .last()
        .is_some_and(|turn| turn.patches.iter().any(|p| p.id == patch.id))
}

/// The question the session's running run waits on (text and when it was asked), if any.
fn open_question(session: &ChatSession) -> Option<(String, Option<String>)> {
    let turn = session.turns.last().filter(|turn| turn.pending)?;
    let tool = find_question(&turn.tools)?;
    let text = tool
        .question
        .as_ref()
        .and_then(|q| q.items.first())
        .map(|item| item.question.clone())
        .unwrap_or_default();
    Some((
        text,
        tool.at.clone().or_else(|| Some(turn.created_at.clone())),
    ))
}

fn find_question(tools: &[ToolActivity]) -> Option<&ToolActivity> {
    tools.iter().find_map(|tool| {
        if tool.status == ToolStatus::Running && tool.question.is_some() {
            return Some(tool);
        }
        tool.run.as_ref().and_then(|run| find_question(&run.tools))
    })
}

#[cfg(test)]
#[path = "now_needs_tests.rs"]
mod tests;
