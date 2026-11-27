//! "Merge and close" from the board: a local task in review has its branch merged into the main
//! checkout, then the task is marked done. A refused merge changes nothing: the task stays in review.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{Task, TaskPatch, TaskSource, TaskStatus};

use crate::{AppState, error::ApiError};

/// `POST /api/tasks/{key}/merge`
pub(crate) async fn merge_and_close(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<Task>, ApiError> {
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    let task = tasks
        .get(&key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    if task.source != TaskSource::Local {
        return Err(ApiError::bad_request(
            "only local tasks can be merged from the board",
        ));
    }
    if task.status != TaskStatus::InReview {
        return Err(ApiError::bad_request("only tasks in review can be merged"));
    }
    let branch = task
        .branch
        .clone()
        .ok_or_else(|| ApiError::bad_request("task has no branch to merge"))?;
    let project = {
        let registry = state.inner.projects.read().await;
        if !registry.is_configured() {
            return Err(ApiError::bad_request("no configured project to merge in"));
        }
        registry
            .active()
            .ok_or_else(|| ApiError::internal("configured project has no active entry"))?
    };
    let merged_project = project.clone();
    let merged_branch = branch.clone();
    tokio::task::spawn_blocking(move || fluid_index::merge_branch(&merged_project, &merged_branch))
        .await
        .map_err(|error| ApiError::internal(format!("merge task stopped: {error}")))?
        .map_err(|error| {
            tracing::warn!(task = %key, %error, "merging task branch failed");
            ApiError::unprocessable(format!("could not merge {branch}: {error}"))
        })?;

    let patch = TaskPatch {
        status: Some(TaskStatus::Done),
        ..Default::default()
    };
    let closed = super::task_local::patch_local(&state, &mut tasks, &key, &patch).await?;
    Ok(Json(closed))
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::{app, write_on};
    use axum::http::{Method, StatusCode};
    use serde_json::json;

    #[tokio::test]
    async fn merging_an_unknown_task_is_not_found() {
        let app = app();
        let (status, _) = write_on(
            &app,
            Method::POST,
            "/api/tasks/local%3A999999/merge",
            json!({}),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
