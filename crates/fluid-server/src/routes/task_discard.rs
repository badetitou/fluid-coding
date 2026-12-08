//! "Discard branch" from the review decision bar: a local task's worktree and branch are removed and the
//! task is archived (recoverable, but without a branch). A refused removal changes nothing.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::BranchDeleteError;
use fluid_core::{Task, TaskPatch, TaskSource, TaskStatus};

use super::branches::remove_branch;
use crate::{AppState, error::ApiError};

/// `POST /api/tasks/{key}/discard`
pub(crate) async fn discard(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<Task>, ApiError> {
    let task = {
        let workspace = state.workspace().await;
        let tasks = workspace.tasks.read().await;
        tasks
            .get(&key)
            .cloned()
            .ok_or_else(|| ApiError::not_found("task not found"))?
    };
    if task.source != TaskSource::Local {
        return Err(ApiError::bad_request(
            "only local tasks have a branch to discard",
        ));
    }
    if let Some(branch) = &task.branch {
        let project = crate::projects::configured_project(&state).await?;
        remove_branch_or_gone(&state, &project, branch).await?;
    }
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    let patch = TaskPatch {
        status: Some(TaskStatus::Archived),
        ..Default::default()
    };
    let archived = super::task_local::patch_local(&state, &mut tasks, &key, &patch).await?;
    Ok(Json(archived))
}

/// A branch that is already gone is not a failure: the goal is that it no longer exists.
async fn remove_branch_or_gone(
    state: &AppState,
    project: &fluid_core::Project,
    branch: &str,
) -> Result<(), ApiError> {
    let base = state.workspace().await.base.clone();
    let blocking_project = project.clone();
    let wanted = branch.to_string();
    let repository = state.repository().await?;
    let exists = tokio::task::spawn_blocking(move || {
        match repository.preview_branch_delete(&blocking_project, &base, &wanted) {
            Err(BranchDeleteError::UnknownBranch(_)) => Ok(false),
            Err(error) => Err(error),
            Ok(_) => Ok(true),
        }
    })
    .await
    .map_err(|error| ApiError::internal(format!("branch check stopped: {error}")))??;
    if exists {
        remove_branch(state, project, branch).await?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "task_discard_tests.rs"]
mod tests;
