//! Wire types of `GET /api/now`; camelCase, mirrored by `packages/contracts/src/now.ts`.

use fluid_core::{ImpactedCell, TaskSource, TaskStatus, TrustMode};
use serde::Serialize;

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
pub(crate) struct ProposedTag {
    pub id: String,
    pub target_key: String,
    pub target_name: String,
    pub confidence: Option<f64>,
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
    pub proposed_tags: Queue<ProposedTag>,
    pub in_review_tasks: Queue<ReviewTask>,
}

/// One cyclic component, as entity keys in the engine's order. Keys are leads to verify in the
/// source: call edges are matched by name, not resolved.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HealthCycle {
    pub entities: Vec<String>,
}

/// Compact view of the cached `ModelAnalysis` plus the cached cell-level impact. The full analysis
/// stays on `/api/model/analysis`; Home only carries what its card renders (ADR-0033).
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelHealth {
    pub generation: String,
    pub cycles: Queue<HealthCycle>,
    pub cyclic_entities: usize,
    pub self_calls: usize,
    pub impacted_cells: Queue<ImpactedCell>,
    /// Warnings from the Model engine, distinct from the index/task-parse `warnings` of `Now`.
    pub warnings: Queue<String>,
}

/// Fields of [`Now`] whose source can fail to read.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NowField {
    CurrentAgent,
    ModelHealth,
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
    pub current_agent: Option<CurrentAgent>,
    pub current_task: Option<CurrentTask>,
    pub next_task: Option<NextTask>,
    pub to_review: ToReview,
    pub review_queue: ReviewQueue,
    pub warnings: Queue<String>,
    pub model_health: Option<ModelHealth>,
    pub errors: Vec<SectionError>,
}
