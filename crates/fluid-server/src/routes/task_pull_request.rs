//! Opens a pull/merge request from a task in review (#209): the task branch is pushed to `origin`,
//! then the connected forge creates the request with the task's title and body. The task stays in
//! review; a refused push or forge write changes nothing and returns the reason.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::PushError;
use fluid_core::{
    NewReview, OpenedPullRequest, Orchestration, PullRequestOffer, Task, TaskSource, TaskStatus,
    base_for_child, pull_request_text,
};

use super::task_forge::{ForgeTarget, resolve};
use crate::{AppState, error::ApiError};

async fn load(state: &AppState, key: &str) -> Result<Task, ApiError> {
    let workspace = state.workspace().await;
    let tasks = workspace.tasks.read().await;
    tasks
        .get(key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found"))
}

/// The forge of the project's `origin`, when an account for it is connected.
async fn connected_target(state: &AppState, task: &Task) -> Result<Option<ForgeTarget>, ApiError> {
    let requested = match task.source {
        TaskSource::Local => None,
        source => Some(source),
    };
    Ok(resolve(state, requested)
        .await?
        .filter(|target| target.connected))
}

/// The branch a child of a stacked parent opens its request into (ADR-0083), or `None` for the
/// default base: a plain task, a first child, or a child whose predecessor is merged.
async fn stacked_base(state: &AppState, task: &Task) -> Option<String> {
    let parent_key = task.parent.as_deref()?;
    let workspace = state.workspace().await;
    let tasks = workspace.tasks.read().await;
    let parent = tasks.get(parent_key)?;
    if parent.orchestration != Orchestration::Stacked {
        return None;
    }
    base_for_child(&super::children_of(&tasks, parent_key), &task.key)
}

/// `GET /api/tasks/{key}/pull-request`: what the decision bar offers as its main action.
pub(crate) async fn offer(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<PullRequestOffer>, ApiError> {
    let task = load(&state, &key).await?;
    let provider = connected_target(&state, &task)
        .await?
        .map(|target| target.kind);
    Ok(Json(PullRequestOffer { provider }))
}

/// `POST /api/tasks/{key}/pull-request`
pub(crate) async fn open(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<OpenedPullRequest>, ApiError> {
    open_request(&state, &key).await.map(Json)
}

/// Pushes a task branch and opens its request. Shared by the route and by an auto run that ends in review.
pub(crate) async fn open_request(
    state: &AppState,
    key: &str,
) -> Result<OpenedPullRequest, ApiError> {
    let task = load(state, key).await?;
    if task.status != TaskStatus::InReview {
        return Err(ApiError::bad_request(
            "only tasks in review can open a pull request",
        ));
    }
    let branch = task
        .branch
        .clone()
        .ok_or_else(|| ApiError::bad_request("task has no branch to push"))?;
    let target = connected_target(state, &task)
        .await?
        .ok_or_else(|| ApiError::bad_request("no forge account is connected to this project"))?;
    let project = {
        let registry = state.inner.projects.read().await;
        if !registry.is_configured() {
            return Err(ApiError::bad_request("no configured project to push from"));
        }
        registry
            .active()
            .ok_or_else(|| ApiError::internal("configured project has no active entry"))?
    };
    let stacked = stacked_base(state, &task).await;
    let pushed_branch = branch.clone();
    let repository = state.repository().await?;
    let base = tokio::task::spawn_blocking(move || {
        repository
            .push_branch(&project, &pushed_branch)
            .map(|()| repository.pull_request_base(&project))
    })
    .await
    .map_err(|error| ApiError::internal(format!("push stopped: {error}")))?
    .map_err(|error| {
        tracing::warn!(task = %key, %error, "pushing task branch failed");
        let reason = match error {
            PushError::Git(error) => error.to_string(),
            other => other.to_string(),
        };
        ApiError::unprocessable(format!("could not push {branch}: {reason}"))
    })?;

    let base = stacked.unwrap_or(base);
    let (title, body) = pull_request_text(&task);
    let forge = crate::forge::bind(state, target.kind)
        .await
        .map_err(|error| ApiError::forge(error, ApiError::bad_gateway))?;
    let review = NewReview {
        title,
        body,
        head: branch.clone(),
        base,
    };
    let created = forge
        .create_review(&target.slug, &review)
        .await
        .map_err(|error| {
            tracing::warn!(task = %key, %error, "opening forge request failed");
            let message = error.message();
            ApiError::forge(error, |_| ApiError::bad_gateway(message))
        })?;
    if task.source == TaskSource::Local {
        record_link(state, key, &created.url).await;
    }
    Ok(OpenedPullRequest {
        provider: target.kind,
        number: created.number,
        url: created.url,
    })
}

/// The request exists on the forge either way: a failed note on the task is logged, not an error.
async fn record_link(state: &AppState, key: &str, url: &str) {
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    if let Err(error) = super::task_local::link_pull_request(state, &mut tasks, key, url).await {
        tracing::warn!(task = %key, ?error, "could not record the pull request on the task");
    }
}

#[cfg(test)]
#[path = "task_pull_request_tests.rs"]
mod tests;
