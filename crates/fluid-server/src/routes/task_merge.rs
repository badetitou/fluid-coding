//! "Merge and close" from the board: a local task in review has its branch merged into the main
//! checkout, then the task is marked done. A refused merge changes nothing: the task stays in review.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{ForgeKind, ForgeReviewState, Task, TaskPatch, TaskSource, TaskStatus};

use crate::{AppState, error::ApiError, forge::parse_review_id};

/// `POST /api/tasks/{key}/merge`
pub(crate) async fn merge_and_close(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<Task>, ApiError> {
    Ok(Json(merge_local(&state, &key).await?))
}

/// Merges a local in-review task's branch into the main checkout and marks it done. Shared by the
/// "Merge and close" button and a card dropped on the Done column (#98).
pub(crate) async fn merge_local(state: &AppState, key: &str) -> Result<Task, ApiError> {
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    let task = tasks
        .get(key)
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
    super::task_local::patch_local(state, &mut tasks, key, &patch).await
}

/// Merges the open pull/merge request(s) of a forge task's branch, then marks the task done. With
/// no open request, or a refused merge, nothing changes and the reason is returned.
pub(crate) async fn merge_forge(state: &AppState, key: &str) -> Result<Task, ApiError> {
    // The forge calls run without the store lock, so the board stays readable while they wait.
    let task = {
        let workspace = state.workspace().await;
        let tasks = workspace.tasks.read().await;
        tasks
            .get(key)
            .cloned()
            .ok_or_else(|| ApiError::not_found("task not found"))?
    };
    let kind = match task.source {
        TaskSource::Github => ForgeKind::GitHub,
        TaskSource::Gitlab => ForgeKind::GitLab,
        TaskSource::Local => {
            return Err(ApiError::bad_request("local tasks are merged into main"));
        }
    };
    let slug = super::task_archive::forge_slug(&task.key)
        .ok_or_else(|| ApiError::bad_request("task key has no repository reference"))?;
    let branch = task
        .branch
        .clone()
        .unwrap_or_else(|| fluid_core::branch_name(&task));
    let reviews = state
        .forge()
        .open_reviews(kind, slug)
        .await
        .map_err(|error| ApiError::bad_gateway(error.to_string()))?;
    let open: Vec<_> = reviews
        .iter()
        .filter(|review| review.state == ForgeReviewState::Open && review.source_branch == branch)
        .collect();
    if open.is_empty() {
        return Err(ApiError::conflict(format!(
            "no open pull or merge request for {branch}"
        )));
    }
    for review in open {
        let (_, number) = parse_review_id(kind, &review.id)?;
        state
            .forge()
            .merge_review(kind, slug, number)
            .await
            .map_err(|error| {
                tracing::warn!(task = %key, %error, "merging forge request failed");
                ApiError::bad_gateway(format!("could not merge {}: {error}", review.url))
            })?;
    }
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    let patch = TaskPatch {
        status: Some(TaskStatus::Done),
        ..Default::default()
    };
    super::task_local::patch_local(state, &mut tasks, key, &patch).await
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
