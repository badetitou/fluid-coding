//! "Merge and close" from the board: a local task in review has its branch merged into the main
//! checkout, then the task is marked done. A refused merge changes nothing: the task stays in review.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{
    ForgeReviewState, Task, TaskPatch, TaskSource, TaskStatus, review_id_is_of, review_number,
    stacked_retargets,
};

use crate::{AppState, error::ApiError};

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
    let repository = state.repository().await?;
    tokio::task::spawn_blocking(move || repository.merge_branch(&merged_project, &merged_branch))
        .await
        .map_err(|error| ApiError::internal(format!("merge task stopped: {error}")))?
        .map_err(|error| {
            tracing::warn!(task = %key, %error, "merging task branch failed");
            ApiError::from(error)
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
    let kind = task
        .source
        .forge()
        .ok_or_else(|| ApiError::bad_request("local tasks are merged into main"))?;
    let slug = super::task_archive::forge_slug(&task.key)
        .ok_or_else(|| ApiError::bad_request("task key has no repository reference"))?;
    let branch = task
        .branch
        .clone()
        .unwrap_or_else(|| fluid_core::branch_name(&task));
    let forge = crate::forge::bind(state, kind)
        .await
        .map_err(|error| ApiError::forge(error, ApiError::bad_gateway))?;
    let reviews = forge
        .open_reviews(slug)
        .await
        .map_err(|error| ApiError::forge(error, ApiError::bad_gateway))?;
    let open: Vec<_> = reviews
        .iter()
        .filter(|review| review.state == ForgeReviewState::Open && review.source_branch == branch)
        .collect();
    if open.is_empty() {
        return Err(ApiError::conflict(format!(
            "no open pull or merge request for {branch}"
        )));
    }
    // An id of another forge is refused before anything is merged.
    if let Some(stray) = open
        .iter()
        .find(|review| !review_id_is_of(forge.kind(), &review.id))
    {
        return Err(ApiError::bad_request(format!(
            "review id {} does not belong to this forge",
            stray.id
        )));
    }
    let merged: Vec<_> = open.iter().map(|review| (*review).clone()).collect();
    for review in open {
        let number =
            review_number(&review.id).ok_or_else(|| ApiError::bad_request("invalid review id"))?;
        forge.merge_review(slug, number).await.map_err(|error| {
            tracing::warn!(task = %key, %error, "merging forge request failed");
            ApiError::forge(error, |error| {
                ApiError::bad_gateway(format!("could not merge {}: {error}", review.url))
            })
        })?;
    }
    // Requests stacked on a merged branch move to its target, so they do not close with it.
    for review in &merged {
        for (number, base) in stacked_retargets(review, &reviews) {
            if let Err(error) = forge.retarget_review(slug, number, &base).await {
                tracing::warn!(task = %key, number, %base, %error, "retargeting stacked request failed");
            }
        }
    }
    // The forge owns the issue, so this is not an edit of it: the reviews are merged and the card is
    // shown as done on the board, as the archive route does after it closes the issue. The next forge
    // refresh derives the card from the forge again. Every other edit stays read-only (`patch_local`).
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    let mut done = tasks
        .get(key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    done.apply(
        &TaskPatch {
            status: Some(TaskStatus::Done),
            ..Default::default()
        },
        &crate::time::now_iso(),
    );
    tasks.upsert(done.clone());
    Ok(done)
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
