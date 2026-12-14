//! `GET /api/now`: the Home aggregate (docs/design/home-now.md). Each source is read once per
//! request; the join happens in the pure [`aggregate`] so the client never joins anything itself.

use std::collections::BTreeSet;

use axum::{Json, extract::State};
use fluid_core::{ChatSession, PatchProposal, Task, TaskStatus, branch_name};

use crate::AppState;

use super::now_fleet::fleet;
use super::now_needs::needs_you;
use super::now_types::*;

const QUEUE_ITEMS: usize = 5;
const PATCH_ITEMS: usize = 10;
const WARNING_ITEMS: usize = 20;
const EXCERPT_CHARS: usize = 140;

/// Everything the aggregate needs, already read once from its source.
pub(crate) struct NowInputs<'a> {
    /// Most recent session, full record (one `get`), if any.
    pub latest: Option<&'a ChatSession>,
    /// Every session, newest first, for the fleet.
    pub sessions: &'a [ChatSession],
    pub tasks: &'a [Task],
    pub patches: &'a [PatchProposal],
    /// Ids recorded by `apply_patch`; those proposals are no longer pending.
    pub applied: &'a BTreeSet<String>,
    pub warnings: &'a [String],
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
        fleet: fleet(inputs.sessions, &pending),
        needs_you: needs_you(inputs.sessions, &pending, inputs.tasks),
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
            in_review_tasks: Queue::capped(in_review(inputs.tasks), QUEUE_ITEMS),
        },
        warnings: Queue::capped(inputs.warnings.to_vec(), WARNING_ITEMS),
        errors: inputs.errors,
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
    let prices = state.inner.prices.clone();
    let sessions: Vec<ChatSession> = read_sessions(&state, &mut errors)
        .await
        .iter()
        .map(|session| session.with_costs(&prices))
        .collect();
    let workspace = state.workspace().await;
    let tasks: Vec<Task> = workspace.tasks.read().await.values().cloned().collect();
    let patches: Vec<PatchProposal> = state.inner.patches.read().await.values().cloned().collect();
    let applied: BTreeSet<String> = state.inner.applied_patches.read().await.clone();
    let project = state.inner.projects.read().await.active();
    let repository = state.repository().await.ok();
    let inputs = NowInputs {
        latest: sessions.first(),
        sessions: &sessions,
        tasks: &tasks,
        patches: &patches,
        applied: &applied,
        warnings: &workspace.warnings,
        errors,
    };
    let now = aggregate(inputs, |key| {
        let path = repository
            .as_ref()?
            .existing_task_worktree(project.as_ref()?, key)?;
        Some(path.to_string_lossy().to_string())
    });
    Json(now)
}

/// One pass over the session files, newest first, fully parsed. A failed read reports both fields
/// that depend on it and serves them empty.
async fn read_sessions(state: &AppState, errors: &mut Vec<SectionError>) -> Vec<ChatSession> {
    match state.inner.chat_sessions.lock().await.sessions() {
        Ok(sessions) => sessions,
        Err(error) => {
            for field in [NowField::CurrentAgent, NowField::Fleet] {
                errors.push(SectionError {
                    field,
                    message: error.to_string(),
                });
            }
            Vec::new()
        }
    }
}

#[cfg(test)]
#[path = "now_tests.rs"]
pub(in crate::routes) mod tests;
