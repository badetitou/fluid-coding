//! "Delete" from the board: local tasks are archived (recoverable), forge issues are closed on the
//! forge. A failed forge close changes nothing locally and is reported to the caller.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{
    IssueBranchCleanup, IssueCleanupError, KeepReason, Task, TaskPatch, TaskSource, TaskStatus,
};
use serde::Serialize;

use crate::{AppState, error::ApiError};

/// What closing a forge issue did to its worktree and branch (#391). Absent when there was nothing to
/// clean up or the setting is off. The tags are the wire contract with the web client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub(crate) enum BranchCleanupReport {
    Removed {
        branch: String,
    },
    Kept {
        branch: String,
        reasons: Vec<String>,
    },
    Failed {
        branch: String,
        message: String,
    },
}

/// The archive response: the task, and the branch cleanup of a closed forge issue, if any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArchiveResponse {
    pub(crate) task: Task,
    pub(crate) branch_cleanup: Option<BranchCleanupReport>,
}

/// `POST /api/tasks/{key}/archive`
pub(crate) async fn archive(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<ArchiveResponse>, ApiError> {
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
            return Ok(Json(ArchiveResponse {
                task: archived,
                branch_cleanup: None,
            }));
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
    drop(tasks);
    // The issue is closed either way: a cleanup that fails or keeps the branch never undoes that.
    let enabled = crate::settings::read(&state.inner.settings_path).cleanup_closed_issue_branches;
    let branch_cleanup = cleanup_after_close(&state, &closed, enabled).await;
    Ok(Json(ArchiveResponse {
        task: closed,
        branch_cleanup,
    }))
}

/// The branch a closed issue's cleanup considers, or `None` when the setting is off (#391). The
/// branch falls back to the task's derived name, as the merge of a forge task does.
pub(super) fn cleanup_branch(enabled: bool, task: &Task) -> Option<String> {
    enabled.then(|| {
        task.branch
            .clone()
            .unwrap_or_else(|| fluid_core::branch_name(task))
    })
}

/// Removes the closed issue's worktree and merged branch (#391). It runs after the forge close, so a
/// failure is traced and reported, never returned as an error: the close stands.
async fn cleanup_after_close(
    state: &AppState,
    task: &Task,
    enabled: bool,
) -> Option<BranchCleanupReport> {
    let branch = cleanup_branch(enabled, task)?;
    let outcome = cleanup_in_repo(state, task, &branch).await;
    if let Err(error) = &outcome {
        tracing::warn!(task = %task.key, branch = %branch, %error, "cleaning up the closed issue's branch failed");
    }
    report(&branch, outcome)
}

async fn cleanup_in_repo(
    state: &AppState,
    task: &Task,
    branch: &str,
) -> Result<IssueBranchCleanup, IssueCleanupError> {
    let project = crate::projects::configured_project(state)
        .await
        .map_err(|_| IssueCleanupError::NoActiveRepo)?;
    let base = state.workspace().await.base.clone();
    let repository = state
        .repository()
        .await
        .map_err(|_| IssueCleanupError::WorkspaceUnbound)?;
    let cleaned = branch.to_string();
    tokio::task::spawn_blocking(move || repository.cleanup_issue_branch(&project, &base, &cleaned))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(task = %task.key, %error, "closed issue branch cleanup stopped");
            Err(IssueCleanupError::NoActiveRepo)
        })
}

/// The response for one cleanup outcome. A branch with nothing to clean up has no report.
pub(super) fn report(
    branch: &str,
    outcome: Result<IssueBranchCleanup, IssueCleanupError>,
) -> Option<BranchCleanupReport> {
    match outcome {
        Ok(IssueBranchCleanup::Nothing) => None,
        Ok(IssueBranchCleanup::Removed { branch }) => Some(BranchCleanupReport::Removed { branch }),
        Ok(IssueBranchCleanup::Kept { branch, reasons }) => Some(BranchCleanupReport::Kept {
            branch,
            reasons: reasons.iter().map(KeepReason::to_string).collect(),
        }),
        Err(error) => Some(BranchCleanupReport::Failed {
            branch: branch.to_string(),
            message: error.to_string(),
        }),
    }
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
