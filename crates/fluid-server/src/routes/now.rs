//! `GET /api/now`: the Home aggregate (docs/design/home-now.md). Each source is read once per
//! request; the join happens in the pure [`aggregate`] so the client never joins anything itself.

use std::collections::BTreeSet;

use axum::{Json, extract::State};
use fluid_core::{
    ChatSession, ChatSessionSummary, Checkpoint, PatchProposal, TagAssignment, TagStatus, Task,
    TaskStatus, branch_name,
};

use crate::AppState;

use super::now_types::*;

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
    /// Checkpoints created by applying a patch are labelled `before <patch id>`.
    pub checkpoints: &'a [Checkpoint],
    pub tags: &'a [TagAssignment],
    pub warnings: &'a [String],
    pub errors: Vec<SectionError>,
}

pub(crate) fn aggregate(
    inputs: NowInputs<'_>,
    worktree_of: impl Fn(&str) -> Option<String>,
) -> Now {
    let applied: BTreeSet<&str> = inputs
        .checkpoints
        .iter()
        .filter_map(|checkpoint| checkpoint.label.strip_prefix("before "))
        .collect();
    let pending: Vec<&PatchProposal> = inputs
        .patches
        .iter()
        .filter(|patch| !applied.contains(patch.id.as_str()))
        .collect();

    let current_agent = inputs.latest.map(|session| {
        let waiting = !session.task_key.is_empty()
            && pending
                .iter()
                .any(|patch| patch.task_key == session.task_key);
        CurrentAgent {
            session_id: session.id.clone(),
            title: session.title.clone(),
            provider: session.agent.clone(),
            task_key: session.task_key.clone(),
            status: if waiting {
                AgentStatus::Waiting
            } else {
                AgentStatus::Done
            },
            turn_count: session.turns.len(),
            trust: serde_json::to_value(session.trust)
                .ok()
                .and_then(|value| value.as_str().map(str::to_string)),
            started_at: session.created_at.clone(),
            updated_at: session.updated_at.clone(),
        }
    });

    let linked = current_agent
        .as_ref()
        .and_then(|agent| inputs.tasks.iter().find(|task| task.key == agent.task_key));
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
        source: format!("{:?}", task.source).to_ascii_lowercase(),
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
    let tasks: Vec<Task> = state.inner.tasks.read().await.values().cloned().collect();
    let patches: Vec<PatchProposal> = state.inner.patches.read().await.values().cloned().collect();
    let checkpoints: Vec<Checkpoint> = state
        .inner
        .checkpoints
        .read()
        .await
        .list()
        .cloned()
        .collect();
    let tags: Vec<TagAssignment> = state.inner.tags.read().await.values().cloned().collect();
    let project = state.inner.projects.read().await.active();
    let inputs = NowInputs {
        latest: latest.as_ref(),
        tasks: &tasks,
        patches: &patches,
        checkpoints: &checkpoints,
        tags: &tags,
        warnings: &state.inner.warnings,
        errors,
    };
    let now = aggregate(inputs, |key| {
        let path = fluid_index::existing_task_worktree(project.as_ref()?, key)?;
        Some(path.to_string_lossy().to_string())
    });
    Json(now)
}

/// One directory read for the list, one file read for the newest session.
async fn read_latest_session(
    state: &AppState,
    errors: &mut Vec<SectionError>,
) -> Option<ChatSession> {
    let store = state.inner.chat_sessions.lock().await;
    let result = store.list().and_then(|summaries: Vec<ChatSessionSummary>| {
        summaries
            .first()
            .map(|first| store.get(&first.id))
            .transpose()
    });
    match result {
        Ok(session) => session,
        Err(error) => {
            errors.push(SectionError {
                field: "currentAgent".into(),
                message: error.to_string(),
            });
            None
        }
    }
}

#[cfg(test)]
#[path = "now_tests.rs"]
mod tests;
