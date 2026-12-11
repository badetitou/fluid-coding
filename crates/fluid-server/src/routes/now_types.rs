//! Wire types of `GET /api/now`; camelCase, mirrored by `packages/contracts/src/now.ts`.

use fluid_core::{TaskSource, TaskStatus, TrustMode};
use serde::Serialize;

use super::now_fleet::FleetAgent;
use super::now_needs::NeedsYouItem;

/// A counted list: `count` is the full size, `items` is capped so the payload stays small.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Queue<T> {
    pub count: usize,
    pub items: Vec<T>,
}

impl<T> Queue<T> {
    pub(super) fn capped(all: Vec<T>, cap: usize) -> Self {
        Self {
            count: all.len(),
            items: all.into_iter().take(cap).collect(),
        }
    }
}

/// Only states derivable from stored data. `running` is the latest turn still `pending`; `failed`
/// needs the last turn's error to be recorded and is not emitted yet.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AgentStatus {
    Running,
    Waiting,
    Done,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CurrentAgent {
    pub session_id: String,
    pub title: String,
    pub provider: String,
    pub task_key: String,
    pub status: AgentStatus,
    pub turn_count: usize,
    pub trust: TrustMode,
    pub started_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CurrentTask {
    pub key: String,
    pub title: String,
    pub status: TaskStatus,
    pub milestone: Option<String>,
    pub branch: Option<String>,
    pub worktree: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NextTask {
    pub key: String,
    pub title: String,
    pub source: TaskSource,
    pub milestone: Option<String>,
    pub labels: Vec<String>,
    pub body_excerpt: String,
    pub more_todo: usize,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PendingPatch {
    pub id: String,
    pub task_key: String,
    /// The task branch the patch was proposed on; the review target that shows it.
    pub branch: Option<String>,
    pub summary: String,
    pub file_count: usize,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewTask {
    pub key: String,
    pub title: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToReview {
    pub patches: Queue<PendingPatch>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewQueue {
    pub in_review_tasks: Queue<ReviewTask>,
}

/// Fields of [`Now`] whose source can fail to read.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NowField {
    CurrentAgent,
    Fleet,
}

/// A source that failed to read; the rest of the aggregate is still served.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SectionError {
    pub field: NowField,
    pub message: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Now {
    /// Every session with its run state; additive, `current_agent` is unchanged.
    pub fleet: Queue<FleetAgent>,
    /// Decisions waiting on the user, ordered by the server (most agents unblocked first, then
    /// oldest); additive, the queues below are unchanged. The client opens on the first item.
    pub needs_you: Queue<NeedsYouItem>,
    pub current_agent: Option<CurrentAgent>,
    pub current_task: Option<CurrentTask>,
    pub next_task: Option<NextTask>,
    pub to_review: ToReview,
    pub review_queue: ReviewQueue,
    pub warnings: Queue<String>,
    pub errors: Vec<SectionError>,
}
