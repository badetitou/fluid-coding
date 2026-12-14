//! `workspace:git`, the built-in Workspace plugin (ADR-0064 R4f): `WorkspacePort` over the git
//! runner. It holds no state; each operation is the function of its module.

use std::path::{Path, PathBuf};

use fluid_core::{
    BranchDeleteError, BranchDeleted, BranchListError, BranchStart, BranchStartError,
    CURRENT_CONTRACT_VERSION, CheckoutState, CurrentBranch, DeletePreview, FileDiff, GitError,
    IssueBranchCleanup, IssueCleanupError, MergeError, PluginHost, PluginKind, PluginManifest,
    PluginPermission, PluginRuntime, Project, PushError, TaskWorktree, WorkspacePort,
    WorktreeEntry, WorktreeListError, WorktreeStartError,
};

use crate::{
    branch, branch_delete, changes, git, merge, model_git, push, review_targets, worktree,
    worktree_list,
};

/// Id of the built-in git Workspace plugin.
pub const GIT_WORKSPACE_ID: &str = "workspace:git";

/// The built-in manifest, also what the registry lists when no implementation is bound.
pub fn git_workspace_manifest() -> PluginManifest {
    PluginManifest {
        id: GIT_WORKSPACE_ID.into(),
        label: "Git".into(),
        kind: PluginKind::Workspace,
        version: "0.1.0".into(),
        capabilities: vec![
            "worktrees".into(),
            "branches".into(),
            "changes".into(),
            "merge".into(),
            "push".into(),
        ],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: "git".into(),
        permissions: vec![
            PluginPermission::WorkspaceRead,
            PluginPermission::WorkspaceWrite,
        ],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: None,
    }
}

/// Git, through the one runner in `git.rs`.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitWorkspace;

impl WorkspacePort for GitWorkspace {
    fn manifest(&self) -> PluginManifest {
        git_workspace_manifest()
    }

    fn changed_files(
        &self,
        project: &Project,
        base: Option<&str>,
        warnings: &mut Vec<String>,
    ) -> Vec<String> {
        changes::collect(project, base, warnings).files
    }

    fn diffs(
        &self,
        project: &Project,
        base: Option<&str>,
        warnings: &mut Vec<String>,
    ) -> Vec<FileDiff> {
        changes::collect_diffs(project, base, warnings)
    }

    fn current_branch(
        &self,
        project: &Project,
        base: &str,
        warnings: &mut Vec<String>,
    ) -> CurrentBranch {
        changes::current_branch(project, base, warnings)
    }

    fn origin_url(&self, project: &Project) -> Option<String> {
        changes::origin_url(project)
    }

    fn checkout_state(&self, root: &Path) -> Option<CheckoutState> {
        model_git::read(root)
    }

    fn diff_patch(&self, root: &Path, base: &str, context: u32) -> Result<String, GitError> {
        let context = format!("-U{context}");
        git::text_lossy(
            root,
            &["diff", base, "--no-color", "--no-ext-diff", &context],
        )
    }

    fn list_worktrees(
        &self,
        project: &Project,
        base: &str,
    ) -> Result<Vec<WorktreeEntry>, WorktreeListError> {
        worktree_list::list_worktrees(project, base)
    }

    fn existing_task_worktree(&self, project: &Project, key: &str) -> Option<PathBuf> {
        worktree::existing_task_worktree(project, key)
    }

    fn start_task_worktree(
        &self,
        project: &Project,
        key: &str,
        branch: &str,
        base: Option<&str>,
    ) -> Result<TaskWorktree, WorktreeStartError> {
        worktree::start_task_worktree(project, key, branch, base)
    }

    fn review_worktree(
        &self,
        project: &Project,
        branch: &str,
    ) -> Result<PathBuf, WorktreeStartError> {
        review_targets::review_worktree(project, branch)
    }

    fn list_local_branches(&self, project: &Project) -> Result<Vec<String>, BranchListError> {
        review_targets::list_local_branches(project)
    }

    fn start_branch(&self, project: &Project, name: &str) -> Result<BranchStart, BranchStartError> {
        branch::start_branch(project, name)
    }

    fn preview_branch_delete(
        &self,
        project: &Project,
        base: &str,
        branch: &str,
    ) -> Result<DeletePreview, BranchDeleteError> {
        branch_delete::preview_branch_delete(project, base, branch)
    }

    fn delete_branch(
        &self,
        project: &Project,
        base: &str,
        branch: &str,
    ) -> Result<BranchDeleted, BranchDeleteError> {
        branch_delete::delete_branch(project, base, branch)
    }

    fn cleanup_issue_branch(
        &self,
        project: &Project,
        base: &str,
        branch: &str,
    ) -> Result<IssueBranchCleanup, IssueCleanupError> {
        branch_delete::cleanup_issue_branch(project, base, branch)
    }

    fn merge_branch(&self, project: &Project, branch: &str) -> Result<(), MergeError> {
        merge::merge_branch(project, branch)
    }

    fn push_branch(&self, project: &Project, branch: &str) -> Result<(), PushError> {
        push::push_branch(project, branch)
    }

    fn pull_request_base(&self, project: &Project) -> String {
        push::pull_request_base(project)
    }
}
