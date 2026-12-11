//! `POST /api/tasks/{key}/drop` (#98): a card dropped on a board column runs that column's action.
//! The decision is `fluid_core::drop_action`; this route only performs it and reports what happened.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{DropAction, DropColumn, Task, TaskContext, drop_action};
use serde::{Deserialize, Serialize};

use super::{task_merge, task_start::StartTaskResponse};
use crate::{AppState, error::ApiError};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DropRequest {
    column: String,
    /// The handoff context of a start, as on `POST /api/tasks/{key}/start`.
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    commands: Vec<String>,
    #[serde(default)]
    rules: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DropResponse {
    /// `none`, `start`, `review` or `merge`: the action that ran.
    action: &'static str,
    task: Task,
    /// Set when the drop started work: the run's branch, worktree and conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    started: Option<StartTaskResponse>,
    /// Set when the drop moved the user into a worktree: the branch that is now in view.
    #[serde(skip_serializing_if = "Option::is_none")]
    review_branch: Option<String>,
    /// Set when the task moved to Done while sub-tasks are still open. Nothing cascades (#150).
    #[serde(skip_serializing_if = "Option::is_none")]
    open_children: Option<usize>,
    /// Set when the task is a stacked parent: the child that started, or why none did (ADR-0083).
    #[serde(skip_serializing_if = "Option::is_none")]
    orchestration: Option<super::task_orchestrate::OrchestrationReport>,
}

pub(crate) async fn drop_on_column(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Json(request): Json<DropRequest>,
) -> Result<Json<DropResponse>, ApiError> {
    let column = DropColumn::parse(&request.column)
        .ok_or_else(|| ApiError::bad_request("unknown column; expected doing, review or done"))?;
    let task = current_task(&state, &key).await?;
    let action = drop_action(&task, column).map_err(ApiError::conflict)?;
    let response = match action {
        DropAction::None => DropResponse {
            action: "none",
            task,
            started: None,
            review_branch: None,
            open_children: None,
            orchestration: None,
        },
        DropAction::Start => {
            let context = TaskContext {
                files_to_read: request.files,
                commands: request.commands,
                rules: request.rules,
                base_branch: None,
            };
            let outcome =
                super::task_orchestrate::start_or_orchestrate(&state, &key, &context).await?;
            let orchestration = outcome.report();
            DropResponse {
                action: if orchestration.is_some() {
                    "orchestrate"
                } else {
                    "start"
                },
                task: current_task(&state, &key).await?,
                started: outcome.started().cloned(),
                review_branch: None,
                open_children: None,
                orchestration,
            }
        }
        DropAction::OpenWorktree { branch } => {
            super::review::focus(&state, Some(branch.clone())).await?;
            DropResponse {
                action: "review",
                task,
                started: None,
                review_branch: Some(branch),
                open_children: None,
                orchestration: None,
            }
        }
        DropAction::Merge => {
            let merged = if task.source == fluid_core::TaskSource::Local {
                task_merge::merge_local(&state, &key).await?
            } else {
                task_merge::merge_forge(&state, &key).await?
            };
            let nested = current_task(&state, &key).await.unwrap_or_else(|err| {
                tracing::warn!(?err, %key, "nesting refresh after merge failed");
                merged
            });
            DropResponse {
                action: "merge",
                open_children: open_children(&nested),
                orchestration: None,
                task: nested,
                started: None,
                review_branch: None,
            }
        }
    };
    Ok(Json(response))
}

async fn current_task(state: &AppState, key: &str) -> Result<Task, ApiError> {
    let workspace = state.workspace().await;
    let tasks = workspace.tasks.read().await;
    tasks
        .get_nested(key)
        .ok_or_else(|| ApiError::not_found("task not found"))
}

/// Sub-tasks not yet done, or `None` when there are none to warn about.
fn open_children(task: &Task) -> Option<usize> {
    let counts = task.nesting.child_counts?;
    Some(counts.total - counts.done).filter(|open| *open > 0)
}

#[cfg(test)]
#[path = "task_drop_tests.rs"]
mod tests;
