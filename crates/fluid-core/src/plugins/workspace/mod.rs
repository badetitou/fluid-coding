//! The Workspace port (ADR-0064 R4f): the only way the kernel touches a repository (worktrees,
//! branches, changes, merge, push, and the git facts the Model and Structure impact read). The trait
//! names the operations and their typed answers; running git is the implementation's business, so this
//! module is pure and wasm32-clean. Operations are blocking: the server calls them on the blocking pool.

mod error;

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

pub use error::*;

use crate::{FileDiff, IssueBranchCleanup, PluginManifest, Project};

/// How many paths and commits a branch-delete preview lists; the counts stay exact.
pub const PREVIEW_LIST_LIMIT: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchStart {
    pub branch: String,
    /// True when the branch did not exist and was created from the current HEAD.
    pub created: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskWorktree {
    pub branch: String,
    /// Absolute path used as the agent's working directory.
    pub path: PathBuf,
    /// True when the branch did not exist and was created from HEAD.
    pub created: bool,
    /// True when an existing worktree for the same branch was reused.
    pub reused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeEntry {
    pub path: PathBuf,
    /// `None` for a detached HEAD.
    pub branch: Option<String>,
    /// Commits ahead of the base branch; `None` when the base or HEAD cannot be resolved.
    pub ahead: Option<u32>,
    /// True for the repo's own checkout (always the first entry git reports).
    pub is_main: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletePreview {
    pub branch: String,
    /// The worktree the branch is checked out in, when it has one.
    pub worktree_path: Option<PathBuf>,
    /// Changed paths in that worktree, capped at [`PREVIEW_LIST_LIMIT`].
    pub uncommitted: Vec<String>,
    pub uncommitted_count: usize,
    /// `<short sha> <subject>` for commits the base does not have, capped at [`PREVIEW_LIST_LIMIT`].
    pub unmerged: Vec<String>,
    pub unmerged_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchDeleted {
    pub branch: String,
    pub worktree_removed: bool,
}

/// Branch of the active repo and how many commits it is ahead of the base. Missing git or a missing
/// base ref yields `None` fields plus a warning; nothing is guessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentBranch {
    pub branch: Option<String>,
    pub ahead: Option<u32>,
}

/// `HEAD` and the paths `git status` lists (modified, added, deleted, renamed, untracked) for one
/// checkout, which is what the Model needs to update incrementally.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckoutState {
    pub head: String,
    pub dirty: BTreeSet<PathBuf>,
}

/// The one port for the repository: git today (`workspace:git`), native only. Every method may
/// block on a child process.
pub trait WorkspacePort: Send + Sync {
    fn manifest(&self) -> PluginManifest;

    /// Changed paths of every repo of the project, in the legacy key-prefixed form (`<key>/<path>`);
    /// only counts read it. `diffs` is the form that matches the Model (active repo unprefixed). With `base`, committed work since
    /// that ref is included. Problems become warnings, never files.
    fn changed_files(
        &self,
        project: &Project,
        base: Option<&str>,
        warnings: &mut Vec<String>,
    ) -> Vec<String>;

    /// Per-file diffs of the working tree against `base`, or against `HEAD` when there is none.
    fn diffs(
        &self,
        project: &Project,
        base: Option<&str>,
        warnings: &mut Vec<String>,
    ) -> Vec<FileDiff>;

    fn current_branch(
        &self,
        project: &Project,
        base: &str,
        warnings: &mut Vec<String>,
    ) -> CurrentBranch;

    /// URL of `origin` in the active repo; the manifest's remote is the fallback.
    fn origin_url(&self, project: &Project) -> Option<String>;

    /// `HEAD` and the dirty paths of the checkout at `root`; `None` when it is not a git checkout.
    fn checkout_state(&self, root: &Path) -> Option<CheckoutState>;

    /// The unified diff of `root`'s working tree against `base`, with `context` lines around changes.
    fn diff_patch(&self, root: &Path, base: &str, context: u32) -> Result<String, GitError>;

    fn list_worktrees(
        &self,
        project: &Project,
        base: &str,
    ) -> Result<Vec<WorktreeEntry>, WorktreeListError>;

    /// Path of the task's worktree when it already exists on disk. Creates nothing.
    fn existing_task_worktree(&self, project: &Project, key: &str) -> Option<PathBuf>;

    /// Creates or reuses the task's worktree for `branch`. A new branch starts from `base` when given
    /// (a missing base is `MissingBase`), else from the current HEAD.
    fn start_task_worktree(
        &self,
        project: &Project,
        key: &str,
        branch: &str,
        base: Option<&str>,
    ) -> Result<TaskWorktree, WorktreeStartError>;

    /// The worktree `branch` is reviewed from, created when none exists yet.
    fn review_worktree(
        &self,
        project: &Project,
        branch: &str,
    ) -> Result<PathBuf, WorktreeStartError>;

    fn list_local_branches(&self, project: &Project) -> Result<Vec<String>, BranchListError>;

    /// Creates or switches to `branch` in the main checkout; refuses over uncommitted work.
    fn start_branch(
        &self,
        project: &Project,
        branch: &str,
    ) -> Result<BranchStart, BranchStartError>;

    /// What deleting `branch` would remove, without changing anything.
    fn preview_branch_delete(
        &self,
        project: &Project,
        base: &str,
        branch: &str,
    ) -> Result<DeletePreview, BranchDeleteError>;

    /// Removes the branch's worktree and the local branch. The caller has decided it is wanted.
    fn delete_branch(
        &self,
        project: &Project,
        base: &str,
        branch: &str,
    ) -> Result<BranchDeleted, BranchDeleteError>;

    /// Removes the worktree and the local branch of a closed issue, only when the branch is merged
    /// into `base`, the worktree has no uncommitted files and the rules allow it. Anything else is
    /// kept and reported with its reasons. Never deletes a remote branch.
    fn cleanup_issue_branch(
        &self,
        project: &Project,
        base: &str,
        branch: &str,
    ) -> Result<IssueBranchCleanup, IssueCleanupError>;

    /// Merges `branch` into the main checkout with a merge commit; a conflicted merge is aborted.
    fn merge_branch(&self, project: &Project, branch: &str) -> Result<(), MergeError>;

    /// Pushes `branch` to `origin` and sets the upstream. Never forces.
    fn push_branch(&self, project: &Project, branch: &str) -> Result<(), PushError>;

    /// The branch a pull request targets.
    fn pull_request_base(&self, project: &Project) -> String;
}
