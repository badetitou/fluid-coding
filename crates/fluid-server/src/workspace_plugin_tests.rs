//! Routes reach the repository through the registry's Workspace plugin, never through git directly.
//! The project here is a plain directory with no repository at all: every answer comes from the fake.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use axum::http::StatusCode;
use fluid_core::{
    BranchDeleteError, BranchDeleted, BranchListError, BranchStart, BranchStartError,
    CheckoutState, CurrentBranch, DeletePreview, DiffStatus, FileDiff, GitError, MergeError,
    PluginManifest, Project, PushError, TaskWorktree, WorkspacePort, WorktreeEntry,
    WorktreeListError, WorktreeStartError,
};

use crate::{AppState, plugin_registry, routes::test_support::get_on};

/// A repository that exists only in memory: one changed file, two worktrees, and a record of every
/// diff base it was asked about.
#[derive(Default)]
struct FakeWorkspace {
    diff_bases: Arc<Mutex<Vec<Option<String>>>>,
}

fn gone() -> GitError {
    GitError::Spawn("the fake workspace has no repository".into())
}

impl WorkspacePort for FakeWorkspace {
    fn manifest(&self) -> PluginManifest {
        fluid_index::git_workspace_manifest()
    }

    fn changed_files(&self, _: &Project, _: Option<&str>, _: &mut Vec<String>) -> Vec<String> {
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
        Some("https://example.com/fake/repo.git".into())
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
    ) -> Result<TaskWorktree, WorktreeStartError> {
        Err(WorktreeStartError::Git(gone()))
    }

    fn review_worktree(&self, _: &Project, _: &str) -> Result<PathBuf, WorktreeStartError> {
        Err(WorktreeStartError::Git(gone()))
    }

    fn list_local_branches(&self, _: &Project) -> Result<Vec<String>, BranchListError> {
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
        Err(BranchDeleteError::UnknownBranch(branch.to_string()))
    }

    fn delete_branch(
        &self,
        _: &Project,
        _: &str,
        _: &str,
    ) -> Result<BranchDeleted, BranchDeleteError> {
        Err(BranchDeleteError::Git(gone()))
    }

    fn merge_branch(&self, _: &Project, _: &str) -> Result<(), MergeError> {
        Err(MergeError::Git(gone()))
    }

    fn push_branch(&self, _: &Project, _: &str) -> Result<(), PushError> {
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
    let snapshot = plugin_registry::snapshot(Vec::new(), analyses, workspaces, None);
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
    assert_eq!(body["remoteUrl"], "https://example.com/fake/repo.git");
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
