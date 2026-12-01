//! `GET /api/now`: the Home aggregate (docs/design/home-now.md). Each source is read once per
//! request; the join happens in the pure [`aggregate`] so the client never joins anything itself.

use std::{collections::BTreeSet, sync::Arc};

use axum::{Json, extract::State};
use fluid_core::{
    ChatSession, PatchProposal, TagAssignment, TagStatus, Task, TaskStatus, branch_name,
};
use fluid_index::{DEFAULT_MAX_DEPTH, analyze_with_seeds};

use crate::{AppState, workspace::WorkspaceSnapshot};

use super::{now_health::model_health, now_types::*};

const QUEUE_ITEMS: usize = 5;
const PATCH_ITEMS: usize = 10;
const WARNING_ITEMS: usize = 20;
const EXCERPT_CHARS: usize = 140;

/// Everything the aggregate needs, already read once from its source.
pub(crate) struct NowInputs<'a> {
    /// Most recent session, full record (one `get`), if any.
    pub latest: Option<&'a ChatSession>,
    pub tasks: &'a [Task],
    pub patches: &'a [PatchProposal],
    /// Ids recorded by `apply_patch`; those proposals are no longer pending.
    pub applied: &'a BTreeSet<String>,
    pub tags: &'a [TagAssignment],
    pub warnings: &'a [String],
    /// Compact Model analysis, or None when its source failed; the rest of Home still renders.
    pub model_health: Option<ModelHealth>,
    pub errors: Vec<SectionError>,
}

pub(crate) fn aggregate(
    inputs: NowInputs<'_>,
    worktree_of: impl Fn(&str) -> Option<String>,
) -> Now {
    let pending: Vec<&PatchProposal> = inputs
        .patches
        .iter()
        .filter(|patch| !inputs.applied.contains(&patch.id))
        .collect();

    let current_agent = inputs.latest.map(|session| {
        let latest = session.turns.last();
        // Running: the latest turn is still pending (a background run has not settled it yet).
        let running = latest.is_some_and(|turn| turn.pending);
        // Waiting: the session's latest turn proposed a patch that is still pending.
        let waiting = latest.is_some_and(|turn| {
            turn.patches
                .iter()
                .any(|proposed| pending.iter().any(|patch| patch.id == proposed.id))
        });
        CurrentAgent {
            session_id: session.id.clone(),
            title: session.title.clone(),
            provider: session.agent.clone(),
            task_key: session.task_key.clone(),
            status: if running {
                AgentStatus::Running
            } else if waiting {
                AgentStatus::Waiting
            } else {
                AgentStatus::Done
            },
            turn_count: session.turns.len(),
            trust: session.trust,
            started_at: session.created_at.clone(),
            updated_at: session.updated_at.clone(),
        }
    });

    // A linked task that is done or still todo is not "current": fall back to the in-progress one.
    let linked = current_agent
        .as_ref()
        .and_then(|agent| inputs.tasks.iter().find(|task| task.key == agent.task_key))
        .filter(|task| matches!(task.status, TaskStatus::InProgress | TaskStatus::InReview));
    let task = linked.or_else(|| {
        inputs
            .tasks
            .iter()
            .filter(|task| task.status == TaskStatus::InProgress)
            .min_by(|a, b| a.number.cmp(&b.number).then_with(|| a.key.cmp(&b.key)))
    });
    let current_task = task.map(|task| {
        let worktree = worktree_of(&task.key);
        CurrentTask {
            key: task.key.clone(),
            title: task.title.clone(),
            status: task.status,
            milestone: task.milestone.clone(),
            branch: task
                .branch
                .clone()
                .or_else(|| worktree.as_ref().map(|_| branch_name(task))),
            worktree,
        }
    });

    Now {
        current_agent,
        current_task,
        next_task: next_task(inputs.tasks),
        to_review: ToReview {
            patches: Queue::capped(
                pending
                    .iter()
                    .map(|patch| PendingPatch {
                        id: patch.id.clone(),
                        task_key: patch.task_key.clone(),
                        branch: inputs
                            .tasks
                            .iter()
                            .find(|task| task.key == patch.task_key)
                            .map(|task| task.branch.clone().unwrap_or_else(|| branch_name(task))),
                        summary: patch.summary.clone(),
                        file_count: patch.files.len(),
                    })
                    .collect(),
                PATCH_ITEMS,
            ),
        },
        review_queue: ReviewQueue {
            proposed_tags: Queue::capped(proposed_tags(inputs.tags), QUEUE_ITEMS),
            in_review_tasks: Queue::capped(in_review(inputs.tasks), QUEUE_ITEMS),
        },
        warnings: Queue::capped(inputs.warnings.to_vec(), WARNING_ITEMS),
        model_health: inputs.model_health,
        errors: inputs.errors,
    }
}

/// Reads the same cached analysis as `/api/model/analysis`. Cell impact stays a separate fact:
/// ADR-0033 forbids mixing entity hops with the cell distances served by `/api/impact`.
async fn read_model_health(
    workspace: Arc<WorkspaceSnapshot>,
    errors: &mut Vec<SectionError>,
) -> Option<ModelHealth> {
    match tokio::task::spawn_blocking(move || {
        let analysis = workspace.analysis.get_or_init(|| {
            analyze_with_seeds(
                &workspace.graph,
                &workspace.changed_symbols,
                DEFAULT_MAX_DEPTH,
            )
        });
        model_health(
            &workspace.generation,
            analysis,
            &workspace.impact.impacted_cells,
        )
    })
    .await
    {
        Ok(health) => Some(health),
        Err(error) => {
            errors.push(SectionError {
                field: NowField::ModelHealth,
                message: format!("analysis task failed: {error}"),
            });
            None
        }
    }
}

/// First `todo` by milestone (tasks without one last), then number, then key. There is no priority
/// field on `Task` yet, so priority is not part of the order.
fn next_task(tasks: &[Task]) -> Option<NextTask> {
    let mut todo: Vec<&Task> = tasks
        .iter()
        .filter(|task| task.status == TaskStatus::Todo)
        .collect();
    todo.sort_by(|a, b| {
        (a.milestone.is_none(), &a.milestone, a.number, &a.key).cmp(&(
            b.milestone.is_none(),
            &b.milestone,
            b.number,
            &b.key,
        ))
    });
    let more_todo = todo.len().saturating_sub(1);
    todo.first().map(|task| NextTask {
        key: task.key.clone(),
        title: task.title.clone(),
        source: task.source,
        milestone: task.milestone.clone(),
        labels: task.labels.clone(),
        body_excerpt: excerpt(&task.body),
        more_todo,
    })
}

fn excerpt(body: &str) -> String {
    body.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.chars().take(EXCERPT_CHARS).collect())
        .unwrap_or_default()
}

fn proposed_tags(tags: &[TagAssignment]) -> Vec<ProposedTag> {
    tags.iter()
        .filter(|tag| tag.status == TagStatus::Proposed)
        .map(|tag| ProposedTag {
            id: tag.id.clone(),
            target_key: tag.target.key.clone(),
            target_name: tag.target.name.clone(),
            confidence: tag
                .provenance
                .confidence
                .map(|value| (f64::from(value) * 100.0).round() / 100.0),
        })
        .collect()
}

fn in_review(tasks: &[Task]) -> Vec<ReviewTask> {
    let mut found: Vec<&Task> = tasks
        .iter()
        .filter(|task| task.status == TaskStatus::InReview)
        .collect();
    found.sort_by(|a, b| a.number.cmp(&b.number).then_with(|| a.key.cmp(&b.key)));
    found
        .into_iter()
        .map(|task| ReviewTask {
            key: task.key.clone(),
            title: task.title.clone(),
        })
        .collect()
}

pub(crate) async fn get(State(state): State<AppState>) -> Json<Now> {
    let mut errors = Vec::new();
    let latest = read_latest_session(&state, &mut errors).await;
    let workspace = state.workspace().await;
    let tasks: Vec<Task> = workspace.tasks.read().await.values().cloned().collect();
    let patches: Vec<PatchProposal> = state.inner.patches.read().await.values().cloned().collect();
    let applied: BTreeSet<String> = state.inner.applied_patches.read().await.clone();
    let tags: Vec<TagAssignment> = workspace.tags.read().await.values().cloned().collect();
    let project = state.inner.projects.read().await.active();
    let model_health = read_model_health(Arc::clone(&workspace), &mut errors).await;
    let inputs = NowInputs {
        latest: latest.as_ref(),
        tasks: &tasks,
        patches: &patches,
        applied: &applied,
        tags: &tags,
        warnings: &workspace.warnings,
        model_health,
        errors,
    };
    let now = aggregate(inputs, |key| {
        let path = fluid_index::existing_task_worktree(project.as_ref()?, key)?;
        Some(path.to_string_lossy().to_string())
    });
    Json(now)
}

/// One pass over the session files: the newest session, fully parsed.
async fn read_latest_session(
    state: &AppState,
    errors: &mut Vec<SectionError>,
) -> Option<ChatSession> {
    match state.inner.chat_sessions.lock().await.latest() {
        Ok(session) => session,
        Err(error) => {
            errors.push(SectionError {
                field: NowField::CurrentAgent,
                message: error.to_string(),
            });
            None
        }
    }
}

#[cfg(test)]
#[path = "now_tests.rs"]
mod tests;
