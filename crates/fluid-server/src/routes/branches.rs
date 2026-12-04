//! Deleting a local branch and its worktree from the branch selector. `GET /api/branches/delete-preview`
//! lists what would go; `POST /api/branches/delete` removes it. The remote is never touched.

use axum::{
    Json,
    extract::{Query, State},
};
use fluid_core::{BranchDeleted, DeletePreview};
use serde::{Deserialize, Serialize};

use super::review;
use crate::{AppState, error::ApiError, workspace};

#[derive(Debug, Deserialize)]
pub(crate) struct BranchQuery {
    branch: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeleteRequest {
    branch: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeletePreviewView {
    branch: String,
    worktree_path: Option<String>,
    uncommitted: Vec<String>,
    uncommitted_count: usize,
    unmerged: Vec<String>,
    unmerged_count: usize,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeletedView {
    branch: String,
    worktree_removed: bool,
}

impl From<DeletePreview> for DeletePreviewView {
    fn from(preview: DeletePreview) -> Self {
        Self {
            branch: preview.branch,
            worktree_path: preview
                .worktree_path
                .map(|path| path.to_string_lossy().into_owned()),
            uncommitted: preview.uncommitted,
            uncommitted_count: preview.uncommitted_count,
            unmerged: preview.unmerged,
            unmerged_count: preview.unmerged_count,
        }
    }
}

impl From<BranchDeleted> for DeletedView {
    fn from(deleted: BranchDeleted) -> Self {
        Self {
            branch: deleted.branch,
            worktree_removed: deleted.worktree_removed,
        }
    }
}

pub(crate) async fn preview(
    State(state): State<AppState>,
    Query(query): Query<BranchQuery>,
) -> Result<Json<DeletePreviewView>, ApiError> {
    let project = review::configured_project(&state).await?;
    let base = state.workspace().await.base.clone();
    let repository = state.repository().await?;
    let preview = tokio::task::spawn_blocking(move || {
        repository.preview_branch_delete(&project, &base, &query.branch)
    })
    .await
    .map_err(|error| ApiError::internal(format!("branch preview stopped: {error}")))?
    .inspect_err(|error| tracing::warn!(%error, "branch delete: preview failed"))?;
    Ok(Json(preview.into()))
}

pub(crate) async fn delete(
    State(state): State<AppState>,
    Json(request): Json<DeleteRequest>,
) -> Result<Json<DeletedView>, ApiError> {
    let project = review::configured_project(&state).await?;
    Ok(Json(
        remove_branch(&state, &project, &request.branch)
            .await?
            .into(),
    ))
}

/// Removes a branch with its worktree and, when the views were reading it, falls back to the main
/// checkout. Shared by the branch selector and "Discard" on the review decision bar.
pub(crate) async fn remove_branch(
    state: &AppState,
    project: &fluid_core::Project,
    branch: &str,
) -> Result<BranchDeleted, ApiError> {
    let base = state.workspace().await.base.clone();
    let wanted = branch.to_string();
    let blocking_project = project.clone();
    let repository = state.repository().await?;
    let deleted = tokio::task::spawn_blocking(move || {
        repository.delete_branch(&blocking_project, &base, &wanted)
    })
    .await
    .map_err(|error| ApiError::internal(format!("branch delete stopped: {error}")))?
    .inspect_err(|error| tracing::warn!(%error, %branch, "branch delete: refused or failed"))?;
    tracing::info!(
        branch = %deleted.branch,
        worktree_removed = deleted.worktree_removed,
        "branch delete: removed"
    );
    // The views may be reading the worktree that was just removed; fall back to the main checkout.
    let reviewing_deleted = state
        .inner
        .review
        .read()
        .await
        .as_ref()
        .is_some_and(|target| target.branch == deleted.branch);
    if reviewing_deleted {
        workspace::replace(state, project, false).await?;
    }
    Ok(deleted)
}

#[cfg(test)]
#[path = "branches_tests.rs"]
mod tests;
