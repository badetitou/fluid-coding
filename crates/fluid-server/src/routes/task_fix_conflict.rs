//! `POST /api/tasks/{key}/fix-conflict`: asks the Fluid Agent to fix a merge conflict on the task's
//! branch, in its worktree, the same way a start runs. Works for local and GitHub tasks; the forge
//! reports the conflict and the agent resolves it.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{TaskContext, TaskSource, merge_conflict_prompt};

use super::task_start::{StartTaskResponse, start_run_with};
use crate::{AppState, error::ApiError};

pub(crate) async fn fix_conflict(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<StartTaskResponse>, ApiError> {
    let source = {
        let workspace = state.workspace().await;
        let tasks = workspace.tasks.read().await;
        tasks
            .get(&key)
            .map(|task| task.source)
            .ok_or_else(|| ApiError::not_found("task not found"))?
    };
    if !matches!(source, TaskSource::Local | TaskSource::Github) {
        return Err(ApiError::bad_request(
            "merge conflict fixes are supported on local and GitHub tasks",
        ));
    }
    let response = start_run_with(
        &state,
        &key,
        &TaskContext::default(),
        merge_conflict_prompt,
        None,
    )
    .await?;
    Ok(Json(response))
}

#[cfg(test)]
#[path = "task_fix_conflict_tests.rs"]
mod tests;
