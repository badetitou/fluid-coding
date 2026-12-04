//! "Delete" from the board: local tasks are archived (recoverable), forge issues are closed on the
//! forge. A failed forge close changes nothing locally and is reported to the caller.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{Task, TaskPatch, TaskSource, TaskStatus};

use crate::{AppState, error::ApiError};

/// `POST /api/tasks/{key}/archive`
pub(crate) async fn archive(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<Task>, ApiError> {
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    let task = tasks
        .get(&key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    let kind = match task.source {
        TaskSource::Local => {
            let patch = TaskPatch {
                status: Some(TaskStatus::Archived),
                ..Default::default()
            };
            let archived = super::task_local::patch_local(&state, &mut tasks, &key, &patch).await?;
            return Ok(Json(archived));
        }
        source => source
            .forge()
            .ok_or_else(|| ApiError::internal("task source has no forge"))?,
    };
    let slug = forge_slug(&task.key)
        .ok_or_else(|| ApiError::bad_request("task key has no repository reference"))?;
    let number = task
        .number
        .ok_or_else(|| ApiError::bad_request("forge task has no issue number"))?;
    let forge = crate::forge::bind(&state, kind)
        .await
        .map_err(|error| ApiError::forge(error, ApiError::bad_gateway))?;
    forge.close_issue(slug, number).await.map_err(|error| {
        tracing::warn!(task = %task.key, %error, "closing forge issue failed");
        ApiError::forge(error, |error| {
            ApiError::bad_gateway(format!(
                "could not close {} on the forge: {error}",
                task.key
            ))
        })
    })?;
    let mut closed = task;
    closed.status = TaskStatus::Done;
    tasks.upsert(closed.clone());
    Ok(Json(closed))
}

/// `POST /api/tasks/{key}/restore`: archived local tasks go back to the todo column.
pub(crate) async fn restore(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<Task>, ApiError> {
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    let task = tasks
        .get(&key)
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    if task.source != TaskSource::Local || task.status != TaskStatus::Archived {
        return Err(ApiError::bad_request(
            "only archived local tasks can be restored",
        ));
    }
    let patch = TaskPatch {
        status: Some(TaskStatus::Todo),
        ..Default::default()
    };
    let restored = super::task_local::patch_local(&state, &mut tasks, &key, &patch).await?;
    Ok(Json(restored))
}

/// `github:owner/repo#12` -> `owner/repo`.
pub(super) fn forge_slug(key: &str) -> Option<&str> {
    let (_, rest) = key.split_once(':')?;
    rest.rsplit_once('#').map(|(slug, _)| slug)
}

#[cfg(test)]
#[path = "task_archive_tests.rs"]
mod tests;
