//! Typed failures of the Workspace port. Each operation keeps its own error, because routes match on
//! the variants; the ones that come from git wrap [`GitError`], so git's own message reaches the user.

use std::fmt;

use crate::DeleteRefusal;

/// Why one git call failed. It carries what git said, never a guess.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GitError {
    /// The program could not be started (not installed, no permission). A missing directory is not
    /// this: `git -C <dir>` starts and exits non-zero, which is [`GitError::Failed`].
    #[error("git could not start: {0}")]
    Spawn(String),
    /// git ran and exited non-zero. `stderr` and `stdout` are trimmed; the display is stderr, else
    /// stdout (a refused merge reports on stdout), else the command and its exit code.
    #[error("{}", failed_message(.args, .code, .stderr, .stdout))]
    Failed {
        args: String,
        code: Option<i32>,
        stderr: String,
        stdout: String,
    },
    /// git succeeded but printed bytes that are not UTF-8, where text was expected.
    #[error("`git {args}` printed output that is not UTF-8")]
    NotUtf8 { args: String },
}

fn failed_message(args: &str, code: &Option<i32>, stderr: &str, stdout: &str) -> String {
    if !stderr.is_empty() {
        stderr.to_string()
    } else if !stdout.is_empty() {
        stdout.to_string()
    } else {
        match code {
            Some(code) => format!("`git {args}` exited with status {code}"),
            None => format!("`git {args}` was stopped by a signal"),
        }
    }
}

impl GitError {
    /// True when git never ran, as opposed to running and refusing.
    pub fn is_unavailable(&self) -> bool {
        matches!(self, Self::Spawn(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchStartError {
    InvalidName(String),
    Dirty,
    NoActiveRepo,
    Git(GitError),
}

impl fmt::Display for BranchStartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(name) => write!(formatter, "`{name}` is not a valid branch name"),
            Self::Dirty => write!(
                formatter,
                "the working tree has uncommitted changes; commit or stash them before starting a task"
            ),
            Self::NoActiveRepo => write!(formatter, "no active repo to create the branch in"),
            Self::Git(error) => write!(formatter, "git failed: {error}"),
        }
    }
}

impl From<GitError> for BranchStartError {
    fn from(error: GitError) -> Self {
        Self::Git(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeStartError {
    InvalidName(String),
    NoActiveRepo,
    Io(String),
    /// The task's directory exists but is not a worktree of the expected branch.
    NotAWorktree(String),
    /// The requested base branch does not exist: never silently replaced by the default branch.
    MissingBase(String),
    Git(GitError),
}

impl fmt::Display for WorktreeStartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(name) => write!(formatter, "`{name}` is not a valid branch name"),
            Self::NoActiveRepo => write!(formatter, "no active repo to create the worktree in"),
            Self::Io(message) => write!(formatter, "filesystem error: {message}"),
            Self::NotAWorktree(message) => write!(formatter, "{message}"),
            Self::MissingBase(base) => write!(formatter, "base branch `{base}` does not exist"),
            Self::Git(error) => write!(formatter, "git failed: {error}"),
        }
    }
}

impl From<GitError> for WorktreeStartError {
    fn from(error: GitError) -> Self {
        Self::Git(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeListError {
    NoActiveRepo,
    Git(GitError),
}

impl fmt::Display for WorktreeListError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoActiveRepo => write!(formatter, "no active repo to list worktrees for"),
            Self::Git(error) => write!(formatter, "git failed: {error}"),
        }
    }
}

impl From<GitError> for WorktreeListError {
    fn from(error: GitError) -> Self {
        Self::Git(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchListError {
    NoActiveRepo,
    Git(GitError),
}

impl fmt::Display for BranchListError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoActiveRepo => write!(formatter, "no active repo to list branches for"),
            Self::Git(error) => write!(formatter, "could not list branches: {error}"),
        }
    }
}

impl From<GitError> for BranchListError {
    fn from(error: GitError) -> Self {
        Self::Git(error)
    }
}

/// Why a closed issue's branch could not be cleaned up (#391). The close itself still stands.
#[derive(Debug)]
pub enum IssueCleanupError {
    NoActiveRepo,
    /// No Workspace plugin is bound, so git cannot be asked.
    WorkspaceUnbound,
    /// The base branch does not exist, so whether the issue's branch is merged cannot be checked.
    MissingBase(String),
    Git(GitError),
}

impl fmt::Display for IssueCleanupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoActiveRepo => write!(formatter, "no active repo to clean up a branch in"),
            Self::WorkspaceUnbound => write!(formatter, "no Workspace plugin is bound"),
            Self::MissingBase(base) => write!(formatter, "base branch `{base}` does not exist"),
            Self::Git(error) => write!(formatter, "git failed: {error}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchDeleteError {
    NoActiveRepo,
    UnknownBranch(String),
    Refused {
        branch: String,
        reason: DeleteRefusal,
    },
    Git(GitError),
    /// The worktree was removed but git kept the branch.
    BranchKept(GitError),
}

impl fmt::Display for BranchDeleteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoActiveRepo => write!(formatter, "no active repo to delete a branch in"),
            Self::UnknownBranch(branch) => write!(formatter, "branch `{branch}` does not exist"),
            Self::Refused { branch, reason } => {
                write!(formatter, "`{branch}` cannot be deleted: {reason}")
            }
            Self::Git(error) => write!(formatter, "git failed: {error}"),
            Self::BranchKept(error) => {
                write!(
                    formatter,
                    "git failed: worktree removed, branch kept: {error}"
                )
            }
        }
    }
}

impl From<GitError> for BranchDeleteError {
    fn from(error: GitError) -> Self {
        Self::Git(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeError {
    NoActiveRepo,
    /// The branch does not exist in the repo.
    UnknownBranch(String),
    /// A merge is already in progress in the main checkout; nothing was touched.
    MergeInProgress,
    /// The main checkout has uncommitted changes to tracked files; nothing was touched.
    DirtyMain(Vec<String>),
    /// git refused the merge (conflicts, dirty files, ...). The merge was aborted.
    Git(GitError),
}

impl fmt::Display for MergeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoActiveRepo => write!(formatter, "no active repo to merge in"),
            Self::UnknownBranch(branch) => write!(formatter, "branch `{branch}` does not exist"),
            Self::MergeInProgress => write!(
                formatter,
                "a merge is already in progress in the main checkout"
            ),
            Self::DirtyMain(files) => write!(
                formatter,
                "the main checkout has uncommitted changes: {}",
                files.join(", ")
            ),
            Self::Git(error) => write!(formatter, "git could not merge: {error}"),
        }
    }
}

impl From<GitError> for MergeError {
    fn from(error: GitError) -> Self {
        Self::Git(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushError {
    NoActiveRepo,
    /// The branch does not exist in the repo.
    UnknownBranch(String),
    /// git refused the push (no remote, auth, non-fast-forward, ...).
    Git(GitError),
}

impl fmt::Display for PushError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoActiveRepo => write!(formatter, "no active repo to push from"),
            Self::UnknownBranch(branch) => write!(formatter, "branch `{branch}` does not exist"),
            Self::Git(error) => write!(formatter, "git could not push: {error}"),
        }
    }
}

impl From<GitError> for PushError {
    fn from(error: GitError) -> Self {
        Self::Git(error)
    }
}
