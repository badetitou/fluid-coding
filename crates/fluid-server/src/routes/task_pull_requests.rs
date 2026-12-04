//! Requests linked to a GitHub or local task, with their CI checks. Read-only, and the forge is queried only
//! when the task panel asks, so the board refresh does not pay for it.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{TaskPullRequests, TaskSource};

use crate::{AppState, error::ApiError};

pub(crate) async fn linked_pull_requests(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<TaskPullRequests>, ApiError> {
    let task = {
        let workspace = state.workspace().await;
        let tasks = workspace.tasks.read().await;
        tasks
            .get(&key)
            .cloned()
            .ok_or_else(|| ApiError::not_found("task not found"))?
    };
    // A local task links by its branch once a pull request was opened from it (#209).
    if !matches!(task.source, TaskSource::Github | TaskSource::Local) {
        return Err(ApiError::bad_request(
            "linked pull requests are read for GitHub and local tasks only",
        ));
    }
    let Some(target) = super::task_forge::resolve(&state, Some(TaskSource::Github)).await? else {
        return Ok(Json(TaskPullRequests::default()));
    };
    if !target.connected {
        return Ok(Json(TaskPullRequests::default()));
    }
    let forge = crate::forge::bind(&state, target.kind)
        .await
        .map_err(|error| ApiError::forge(error, ApiError::bad_gateway))?;
    let pull_requests = forge
        .linked_pull_requests(&target.slug, &task)
        .await
        .map_err(|error| {
            tracing::warn!(%error, task = %key, "forge: cannot read linked pull requests");
            ApiError::forge(error, ApiError::bad_gateway)
        })?;
    Ok(Json(TaskPullRequests { pull_requests }))
}
