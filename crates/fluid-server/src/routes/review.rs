//! `GET /api/review`: the branch the views read and the branches that can be picked.
//! `POST /api/review`: pick a branch, or `null` for the main checkout again.

use std::path::PathBuf;

use axum::{Json, extract::State};
use fluid_core::{WorkspacePort, WorktreeEntry};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    error::ApiError,
    review::{self, ReviewTarget},
    workspace,
};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewTargetView {
    branch: String,
    path: String,
    base: String,
    task_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewOptionView {
    branch: String,
    /// `main`, `task` (a worktree started for a task), `worktree` or `branch` (no worktree yet).
    kind: &'static str,
    path: Option<String>,
    task_key: Option<String>,
    ahead: Option<u32>,
    current: bool,
    /// Why the branch cannot be deleted from the selector; `None` when it can.
    delete_blocker: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewStateView {
    /// `None` while the views read the main checkout.
    active: Option<ReviewTargetView>,
    options: Vec<ReviewOptionView>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SelectRequest {
    /// Branch to review; `null` returns to the main checkout.
    branch: Option<String>,
}

pub(crate) async fn get(State(state): State<AppState>) -> Result<Json<ReviewStateView>, ApiError> {
    Ok(Json(current_state(&state).await?))
}

pub(crate) async fn select(
    State(state): State<AppState>,
    Json(request): Json<SelectRequest>,
) -> Result<Json<ReviewStateView>, ApiError> {
    focus(&state, request.branch).await?;
    Ok(Json(current_state(&state).await?))
}

/// Points the views at a branch's checkout (or the main checkout when `None`). Shared by the topbar
/// selector and a task card dropped on the Review column (#98).
pub(crate) async fn focus(state: &AppState, branch: Option<String>) -> Result<(), ApiError> {
    let project = configured_project(state).await?;
    let Some(branch) = branch else {
        workspace::replace(state, &project, false).await?;
        return Ok(());
    };
    let base = state.workspace().await.base.clone();
    let blocking_project = project.clone();
    let install_base = base.clone();
    let wanted = branch.clone();
    let repository = state.repository().await?;
    let resolved = tokio::task::spawn_blocking(move || {
        resolve(repository.as_ref(), &blocking_project, &base, &wanted)
    })
    .await
    .map_err(|error| ApiError::internal(format!("review task stopped: {error}")))??;
    match resolved {
        Resolved::Main => workspace::replace(state, &project, false).await?,
        Resolved::Worktree(path) => {
            let target = ReviewTarget {
                branch,
                path,
                base: install_base,
            };
            review::install(state, &project, target).await?;
        }
    }
    Ok(())
}

enum Resolved {
    Main,
    Worktree(PathBuf),
}

/// The main checkout for its own branch, the existing worktree for a branch that has one, and a new
/// worktree for a local branch that has none. Git runs here, so the caller keeps it off the runtime.
fn resolve(
    repository: &dyn WorkspacePort,
    project: &fluid_core::Project,
    base: &str,
    branch: &str,
) -> Result<Resolved, ApiError> {
    let entries = repository
        .list_worktrees(project, base)
        .map_err(ApiError::bad_request)?;
    if let Some(entry) = entries
        .iter()
        .find(|entry| entry.branch.as_deref() == Some(branch))
    {
        return Ok(if entry.is_main {
            Resolved::Main
        } else {
            Resolved::Worktree(entry.path.clone())
        });
    }
    let branches = repository
        .list_local_branches(project)
        .map_err(ApiError::bad_request)?;
    if !branches.iter().any(|name| name == branch) {
        return Err(ApiError::not_found(format!(
            "branch `{branch}` does not exist"
        )));
    }
    repository
        .review_worktree(project, branch)
        .map(Resolved::Worktree)
        .map_err(ApiError::bad_request)
}

pub(crate) async fn configured_project(state: &AppState) -> Result<fluid_core::Project, ApiError> {
    let registry = state.inner.projects.read().await;
    if !registry.is_configured() {
        return Err(ApiError::bad_request("no configured project to review"));
    }
    registry
        .active()
        .ok_or_else(|| ApiError::internal("configured project has no active entry"))
}

async fn current_state(state: &AppState) -> Result<ReviewStateView, ApiError> {
    let project = {
        let registry = state.inner.projects.read().await;
        match registry
            .is_configured()
            .then(|| registry.active())
            .flatten()
        {
            Some(project) => project,
            None => {
                return Ok(ReviewStateView {
                    active: None,
                    options: Vec::new(),
                });
            }
        }
    };
    let workspace = state.workspace().await;
    let base = workspace.base.clone();
    let keys: Vec<String> = workspace
        .tasks
        .read()
        .await
        .values()
        .map(|task| task.key.clone())
        .collect();
    let listed_base = base.clone();
    let repository = state.repository().await?;
    let (worktrees, branches) = tokio::task::spawn_blocking(move || {
        (
            repository.list_worktrees(&project, &listed_base),
            repository.list_local_branches(&project),
        )
    })
    .await
    .map_err(|error| ApiError::internal(format!("review listing stopped: {error}")))?;
    let worktrees = worktrees.map_err(ApiError::bad_request)?;
    let branches = branches.unwrap_or_else(|error| {
        tracing::warn!(%error, "review: branches unavailable");
        Vec::new()
    });
    let active = state.inner.review.read().await.clone();
    let options = build_options(
        &worktrees,
        &branches,
        &keys,
        active.as_ref().map(|t| t.branch.as_str()),
        &base,
    );
    let active_view = active.map(|target| ReviewTargetView {
        task_key: options
            .iter()
            .find(|option| option.branch == target.branch)
            .and_then(|option| option.task_key.clone()),
        branch: target.branch,
        path: target.path.to_string_lossy().into_owned(),
        base: target.base,
    });
    Ok(ReviewStateView {
        active: active_view,
        options,
    })
}

/// Main first, then task worktrees, other worktrees and branches without a worktree, each sorted.
fn build_options(
    worktrees: &[WorktreeEntry],
    branches: &[String],
    keys: &[String],
    active: Option<&str>,
    base: &str,
) -> Vec<ReviewOptionView> {
    let mut options: Vec<ReviewOptionView> = Vec::new();
    for entry in worktrees {
        let Some(branch) = entry.branch.clone() else {
            continue;
        };
        let task_key = fluid_index::linked_task_key(&entry.path, keys.iter().map(String::as_str))
            .map(str::to_string);
        let kind = match (entry.is_main, &task_key) {
            (true, _) => "main",
            (false, Some(_)) => "task",
            (false, None) => "worktree",
        };
        options.push(ReviewOptionView {
            current: match active {
                None => entry.is_main,
                Some(name) => name == branch,
            },
            delete_blocker: delete_blocker(&branch, base, entry.is_main),
            branch,
            kind,
            path: Some(entry.path.to_string_lossy().into_owned()),
            task_key,
            ahead: entry.ahead,
        });
    }
    for name in branches {
        if options.iter().any(|option| &option.branch == name) {
            continue;
        }
        options.push(ReviewOptionView {
            branch: name.clone(),
            kind: "branch",
            path: None,
            task_key: None,
            ahead: None,
            current: active == Some(name.as_str()),
            delete_blocker: delete_blocker(name, base, false),
        });
    }
    options.sort_by_key(|option| (rank(option.kind), option.branch.clone()));
    options
}

fn delete_blocker(branch: &str, base: &str, checked_out_in_main: bool) -> Option<String> {
    fluid_core::delete_refusal(branch, base, checked_out_in_main).map(|reason| reason.to_string())
}

fn rank(kind: &str) -> u8 {
    match kind {
        "main" => 0,
        "task" => 1,
        "worktree" => 2,
        _ => 3,
    }
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;
