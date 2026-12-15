//! Routes reach the repository through the registry's Workspace plugin, never through git directly.
//! The project here is a plain directory with no repository at all: every answer comes from the fake.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use axum::http::{Method, StatusCode};
use fluid_core::{
    BranchDeleteError, BranchDeleted, BranchListError, BranchStart, BranchStartError,
    CheckoutState, CurrentBranch, DeletePreview, DiffStatus, FileDiff, GitError,
    IssueBranchCleanup, IssueCleanupError, MergeError, PluginManifest, Project, PushError,
    TaskWorktree, WorkspacePort, WorktreeEntry, WorktreeListError, WorktreeStartError,
};
use serde_json::json;

use crate::{
    AppState, plugin_registry,
    routes::test_support::{get_on, write_on},
};

/// A repository that exists only in memory: one changed file, two worktrees, and a record of every
/// diff base it was asked about.
#[derive(Default)]
struct FakeWorkspace {
    diff_bases: Arc<Mutex<Vec<Option<String>>>>,
    /// Every operation that reached the fake, by name.
    calls: Arc<Mutex<Vec<&'static str>>>,
    /// Makes `list_local_branches` fail, to reach `BranchListError::Git`.
    branches_fail: bool,
}

impl FakeWorkspace {
    fn note(&self, call: &'static str) {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push(call);
        }
    }
}

fn gone() -> GitError {
    GitError::Spawn("the fake workspace has no repository".into())
}

impl WorkspacePort for FakeWorkspace {
    fn manifest(&self) -> PluginManifest {
        fluid_index::git_workspace_manifest()
    }

    fn changed_files(&self, _: &Project, _: Option<&str>, _: &mut Vec<String>) -> Vec<String> {
        self.note("changed_files");
        vec!["app/fake.txt".into()]
    }

    fn diffs(&self, _: &Project, base: Option<&str>, _: &mut Vec<String>) -> Vec<FileDiff> {
        if let Ok(mut bases) = self.diff_bases.lock() {
            bases.push(base.map(str::to_string));
        }
        vec![FileDiff {
            path: "app/fake.txt".into(),
            status: DiffStatus::Added,
            additions: 0,
            deletions: 0,
            lines: Vec::new(),
        }]
    }

    fn current_branch(&self, _: &Project, _: &str, _: &mut Vec<String>) -> CurrentBranch {
        CurrentBranch {
            branch: Some("fake-branch".into()),
            ahead: Some(3),
        }
    }

    fn origin_url(&self, _: &Project) -> Option<String> {
        Some("https://github.com/fake/repo.git".into())
    }

    fn checkout_state(&self, _: &Path) -> Option<CheckoutState> {
        None
    }

    fn diff_patch(&self, _: &Path, _: &str, _: u32) -> Result<String, GitError> {
        Err(gone())
    }

    fn list_worktrees(
        &self,
        _: &Project,
        _: &str,
    ) -> Result<Vec<WorktreeEntry>, WorktreeListError> {
        self.note("list_worktrees");
        Ok(vec![
            WorktreeEntry {
                path: PathBuf::from("/fake/main"),
                branch: Some("main".into()),
                ahead: Some(0),
                is_main: true,
            },
            WorktreeEntry {
                path: PathBuf::from("/fake/other"),
                branch: Some("spike".into()),
                ahead: Some(2),
                is_main: false,
            },
        ])
    }

    fn existing_task_worktree(&self, _: &Project, _: &str) -> Option<PathBuf> {
        None
    }

    fn start_task_worktree(
        &self,
        _: &Project,
        _: &str,
        _: &str,
        _: Option<&str>,
    ) -> Result<TaskWorktree, WorktreeStartError> {
        self.note("start_task_worktree");
        Err(WorktreeStartError::NotAWorktree(
            "the task directory is not a worktree".into(),
        ))
    }

    fn review_worktree(&self, _: &Project, _: &str) -> Result<PathBuf, WorktreeStartError> {
        Err(WorktreeStartError::Git(gone()))
    }

    fn list_local_branches(&self, _: &Project) -> Result<Vec<String>, BranchListError> {
        self.note("list_local_branches");
        if self.branches_fail {
            return Err(BranchListError::Git(gone()));
        }
        Ok(vec!["main".into(), "spike".into()])
    }

    fn start_branch(&self, _: &Project, _: &str) -> Result<BranchStart, BranchStartError> {
        Err(BranchStartError::Git(gone()))
    }

    fn preview_branch_delete(
        &self,
        _: &Project,
        _: &str,
        branch: &str,
    ) -> Result<DeletePreview, BranchDeleteError> {
        self.note("preview_branch_delete");
        Err(BranchDeleteError::UnknownBranch(branch.to_string()))
    }

    fn delete_branch(
        &self,
        _: &Project,
        _: &str,
        _: &str,
    ) -> Result<BranchDeleted, BranchDeleteError> {
        self.note("delete_branch");
        Err(BranchDeleteError::BranchKept(gone()))
    }

    fn cleanup_issue_branch(
        &self,
        _: &Project,
        _: &str,
        _: &str,
    ) -> Result<IssueBranchCleanup, IssueCleanupError> {
        self.note("cleanup_issue_branch");
        Err(IssueCleanupError::NoActiveRepo)
    }

    fn merge_branch(&self, _: &Project, _: &str) -> Result<(), MergeError> {
        self.note("merge_branch");
        Err(MergeError::UnknownBranch("1-task".into()))
    }

    fn push_branch(&self, _: &Project, _: &str) -> Result<(), PushError> {
        self.note("push_branch");
        Err(PushError::Git(gone()))
    }

    fn pull_request_base(&self, _: &Project) -> String {
        "fake-base".into()
    }
}

/// A configured project in a directory that is not a git repository.
async fn state(name: &str, workspaces: Vec<Arc<dyn WorkspacePort>>) -> AppState {
    let root = std::env::temp_dir().join(format!("fluid-workspace-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join(".fluid-coding")).expect("config dir");
    fs::write(
        root.join(".fluid-coding/project.json"),
        r#"{"version":1,"id":"fake-ws","name":"Fake","repos":[{"key":"app","path":"."}]}"#,
    )
    .expect("manifest");
    let state = AppState::try_new_in(root).expect("state");
    let analyses = crate::analysis_plugins::standalone_analyses();
    let forges = state.forge().plugins();
    let snapshot = plugin_registry::snapshot(forges, analyses, workspaces, None);
    *state.inner.plugins.write().await = Arc::new(snapshot);
    state
}

#[tokio::test]
async fn the_changes_route_answers_what_the_registered_workspace_returns() {
    let fake = FakeWorkspace::default();
    let bases = fake.diff_bases.clone();
    let app = crate::app(state("changes", vec![Arc::new(fake)]).await);
    let (status, body) = get_on(&app, "/api/changes").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["files"][0]["path"], "app/fake.txt", "{body}");
    assert_eq!(bases.lock().expect("bases").as_slice(), [None]);
}

#[tokio::test]
async fn the_worktree_and_repo_routes_read_the_registered_workspace() {
    let app = crate::app(state("lists", vec![Arc::new(FakeWorkspace::default())]).await);
    let (status, body) = get_on(&app, "/api/worktrees").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body[1]["branch"], "spike", "{body}");
    assert_eq!(body[1]["ahead"], 2);
    let (status, body) = get_on(&app, "/api/repo").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["branch"], "fake-branch");
    assert_eq!(body["ahead"], 3);
    assert_eq!(body["remoteUrl"], "https://github.com/fake/repo.git");
}

/// The fake, a handle on what reaches it, and an app whose registry holds only the fake.
async fn app_with(name: &str, fake: FakeWorkspace) -> (axum::Router, AppState, Calls) {
    let calls = fake.calls.clone();
    let state = state(name, vec![Arc::new(fake)]).await;
    (crate::app(state.clone()), state, calls)
}

type Calls = Arc<Mutex<Vec<&'static str>>>;

fn reached(calls: &Calls) -> Vec<&'static str> {
    calls.lock().expect("calls").clone()
}

/// A local task in review on `1-task`.
async fn in_review(state: &AppState) {
    let mut task = fluid_core::Task::local(1, "First task", "2026-01-01T00:00:00Z");
    task.status = fluid_core::TaskStatus::InReview;
    task.branch = Some("1-task".into());
    state.workspace().await.tasks.write().await.upsert(task);
}

#[tokio::test]
async fn starting_a_task_reaches_the_workspace_and_a_not_a_worktree_error_is_a_500_without_git_in_it()
 {
    let (app, state, calls) = app_with("start", FakeWorkspace::default()).await;
    let settings = crate::settings::GeneralSettings {
        default_agent: Some("opencode".into()),
        ..Default::default()
    };
    crate::settings::write(&state.inner.settings_path, &settings).expect("settings");
    in_review(&state).await;
    let (status, body) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/start", json!({})).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    assert_eq!(
        body["error"], "the task directory is not a worktree",
        "{body}"
    );
    assert_eq!(reached(&calls), ["start_task_worktree"]);
}

#[tokio::test]
async fn merging_a_task_reaches_the_workspace_and_its_unknown_branch_is_a_404() {
    let (app, state, calls) = app_with("merge", FakeWorkspace::default()).await;
    in_review(&state).await;
    let (status, body) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/merge", json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(reached(&calls), ["merge_branch"]);
}

#[tokio::test]
async fn opening_a_pull_request_pushes_through_the_workspace() {
    let (app, state, calls) = app_with("push", FakeWorkspace::default()).await;
    state
        .forge()
        .fetch(&fluid_core::ForgeRequest::AddAccount(
            serde_json::from_value(json!({
                "kind": "github", "label": "Fake", "username": "alice", "token": "fake-token",
            }))
            .expect("input"),
        ))
        .await
        .expect("account");
    in_review(&state).await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/pull-request",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|message| message.contains("could not push 1-task")),
        "{body}"
    );
    assert_eq!(reached(&calls), ["push_branch"]);
}

#[tokio::test]
async fn discarding_a_task_checks_then_archives_through_the_workspace() {
    let (app, state, calls) = app_with("discard", FakeWorkspace::default()).await;
    // Archiving writes the task's issue file, so the task is created through the API first.
    let (status, created) = write_on(
        &app,
        Method::POST,
        "/api/tasks",
        json!({ "title": "First task" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    {
        let workspace = state.workspace().await;
        let mut tasks = workspace.tasks.write().await;
        let mut task = tasks.get("local:1").cloned().expect("created task");
        task.branch = Some("1-task".into());
        tasks.upsert(task);
    }
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/discard",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "archived");
    assert_eq!(reached(&calls), ["preview_branch_delete"]);
}

#[tokio::test]
async fn deleting_a_branch_whose_worktree_went_but_branch_stayed_is_a_500() {
    let (app, _state, calls) = app_with("delete", FakeWorkspace::default()).await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/branches/delete",
        json!({ "branch": "spike" }),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|message| message.contains("worktree removed, branch kept")),
        "{body}"
    );
    assert_eq!(reached(&calls), ["delete_branch"]);
}

#[tokio::test]
async fn the_review_post_resolves_branches_through_the_workspace() {
    let (app, _state, calls) = app_with("review", FakeWorkspace::default()).await;
    // A successful pick rebuilds the registry (a project change does), which drops the fake; the
    // refusal of an unknown branch is the answer that can only come from the fake's two listings.
    let (status, _) = write_on(
        &app,
        Method::POST,
        "/api/review",
        json!({ "branch": "nope" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(reached(&calls), ["list_worktrees", "list_local_branches"]);
}

#[tokio::test]
async fn a_branch_listing_that_git_refuses_is_a_400_that_says_so() {
    let fake = FakeWorkspace {
        branches_fail: true,
        ..FakeWorkspace::default()
    };
    let (app, _state, _calls) = app_with("branches-fail", fake).await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/review",
        json!({ "branch": "nope" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|message| message.starts_with("could not list branches:")),
        "{body}"
    );
}

#[tokio::test]
async fn without_a_workspace_plugin_now_and_repo_degrade_instead_of_failing() {
    let app = crate::app(state("degrade", Vec::new()).await);
    let (status, body) = get_on(&app, "/api/repo").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["name"], "Fake");
    assert!(body["branch"].is_null() && body["ahead"].is_null());
    assert!(body["remoteUrl"].is_null());
    let (status, body) = get_on(&app, "/api/now").await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn a_registry_without_a_workspace_plugin_is_a_typed_503() {
    let app = crate::app(state("unbound", Vec::new()).await);
    for path in ["/api/changes", "/api/worktrees"] {
        let (status, body) = get_on(&app, path).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}: {body}");
        assert_eq!(body["code"], "workspace_unbound", "{path}");
    }
}

#[tokio::test]
async fn the_built_in_git_workspace_is_listed_bound_on_the_workspace_port() {
    let app = crate::app(state("listed", plugin_registry::builtin_workspaces()).await);
    let (status, body) = get_on(&app, "/api/plugins").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let port = body["ports"]
        .as_array()
        .and_then(|ports| ports.iter().find(|port| port["kind"] == "workspace"))
        .expect("workspace port");
    assert_eq!(port["plugins"][0]["manifest"]["id"], "workspace:git");
    assert_eq!(port["plugins"][0]["bound"], true);
}
