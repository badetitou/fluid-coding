//! `GET /api/review`: the branch the views read and the branches that can be picked.
//! `POST /api/review`: pick a branch, or `null` for the main checkout again.

use std::path::PathBuf;

use axum::{Json, extract::State};
use fluid_index::WorktreeEntry;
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
    let base = state.workspace().await.impact.base.clone();
    let blocking_project = project.clone();
    let install_base = base.clone();
    let wanted = branch.clone();
    let resolved = tokio::task::spawn_blocking(move || resolve(&blocking_project, &base, &wanted))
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
fn resolve(project: &fluid_core::Project, base: &str, branch: &str) -> Result<Resolved, ApiError> {
    let entries = fluid_index::list_worktrees(project, base).map_err(ApiError::bad_request)?;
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
    let branches = fluid_index::list_local_branches(project).map_err(ApiError::bad_request)?;
    if !branches.iter().any(|name| name == branch) {
        return Err(ApiError::not_found(format!(
            "branch `{branch}` does not exist"
        )));
    }
    fluid_index::review_worktree(project, branch)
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
    let base = workspace.impact.base.clone();
    let keys: Vec<String> = workspace
        .tasks
        .read()
        .await
        .values()
        .map(|task| task.key.clone())
        .collect();
    let listed_base = base.clone();
    let (worktrees, branches) = tokio::task::spawn_blocking(move || {
        (
            fluid_index::list_worktrees(&project, &listed_base),
            fluid_index::list_local_branches(&project),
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
mod tests {
    use super::*;
    use crate::routes::test_support::get;
    use axum::http::StatusCode;
    use std::fs;

    #[tokio::test]
    async fn lists_no_branches_when_no_project_is_configured() {
        let (status, body) = get("/api/review").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, serde_json::json!({ "active": null, "options": [] }));
    }

    #[test]
    fn branches_without_a_worktree_come_after_worktrees() {
        let worktrees = vec![WorktreeEntry {
            path: PathBuf::from("/repo"),
            branch: Some("main".into()),
            ahead: Some(0),
            is_main: true,
        }];
        let branches = vec!["main".to_string(), "spike".to_string()];
        let options = build_options(&worktrees, &branches, &[], None, "main");
        let kinds: Vec<(&str, &str)> = options
            .iter()
            .map(|option| (option.kind, option.branch.as_str()))
            .collect();
        assert_eq!(kinds, [("main", "main"), ("branch", "spike")]);
        assert!(options[0].current);
    }

    fn repo_with_branch() -> std::path::PathBuf {
        use std::{
            fs,
            process::Command,
            time::{SystemTime, UNIX_EPOCH},
        };
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("fluid-review-{nanos}-{}", std::process::id()));
        fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
        fs::write(
            path.join(".fluid-coding/project.json"),
            serde_json::json!({
                "version": 1,
                "id": "review-one",
                "name": "Review one",
                "repos": [{ "key": "app", "path": "." }],
            })
            .to_string(),
        )
        .expect("manifest");
        fs::write(path.join("a.txt"), "one\n").expect("source");
        let git = |args: &[&str]| {
            let status = Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(args)
                .status()
                .expect("git");
            assert!(status.success(), "git {args:?} failed");
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "init"]);
        git(&["checkout", "-q", "-b", "1-first-task"]);
        fs::write(path.join("a.txt"), "two\n").expect("change");
        git(&["commit", "-q", "-am", "agent work"]);
        git(&["checkout", "-q", "main"]);
        path
    }

    #[tokio::test]
    async fn reviewing_a_branch_shows_its_committed_changes_until_main_is_back() {
        use crate::routes::test_support::{get_on, write_on};
        use axum::http::{Method, StatusCode};

        let path = repo_with_branch();
        let state = crate::AppState::try_new_in(path.clone()).expect("state");
        let app = crate::app(state);

        let (status, body) = get_on(&app, "/api/changes").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["files"], serde_json::json!([]), "main is clean");
        assert_eq!(body["tree"], serde_json::json!([]));

        let (status, body) = write_on(
            &app,
            Method::POST,
            "/api/review",
            serde_json::json!({ "branch": "1-first-task" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["active"]["branch"], "1-first-task");
        assert_eq!(body["active"]["base"], "main");

        let (_, changes) = get_on(&app, "/api/changes").await;
        assert!(changes["files"].to_string().contains("a.txt"), "{changes}");

        let (status, body) = write_on(
            &app,
            Method::POST,
            "/api/review",
            serde_json::json!({ "branch": null }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["active"], serde_json::Value::Null);
        let (_, changes) = get_on(&app, "/api/changes").await;
        assert_eq!(changes["files"], serde_json::json!([]));
        fs::remove_dir_all(path).expect("cleanup");
    }
}
