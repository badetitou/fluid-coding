//! Deletes a local branch and its worktree from the branch selector. The remote is never touched and
//! nothing is recoverable afterwards. Git runs here; the refusal rule lives in `fluid-core`.

use std::{
    fmt,
    path::{Path, PathBuf},
    process::Command,
};

use fluid_core::{DeleteRefusal, Project, delete_refusal};

use crate::{list_local_branches, list_worktrees};

/// How many paths and commits the preview lists; the counts stay exact.
pub const PREVIEW_LIST_LIMIT: usize = 20;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchDeleteError {
    NoActiveRepo,
    UnknownBranch(String),
    Refused {
        branch: String,
        reason: DeleteRefusal,
    },
    /// git failed; when the worktree was already removed the message says the branch was kept.
    Git(String),
}

impl fmt::Display for BranchDeleteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoActiveRepo => write!(formatter, "no active repo to delete a branch in"),
            Self::UnknownBranch(branch) => write!(formatter, "branch `{branch}` does not exist"),
            Self::Refused { branch, reason } => {
                write!(formatter, "`{branch}` cannot be deleted: {reason}")
            }
            Self::Git(message) => write!(formatter, "git failed: {message}"),
        }
    }
}

struct Target {
    repo_dir: PathBuf,
    worktree: Option<PathBuf>,
}

/// What deleting `branch` would remove, without changing anything.
pub fn preview_branch_delete(
    project: &Project,
    base: &str,
    branch: &str,
) -> Result<DeletePreview, BranchDeleteError> {
    let target = resolve(project, base, branch)?;
    let (uncommitted, uncommitted_count) = match &target.worktree {
        Some(path) => capped(
            git_lines(path, &["status", "--porcelain"])?
                .into_iter()
                // `XY path`: the status code is not part of the list shown to the user.
                .map(|line| line.get(3..).unwrap_or(&line).to_string())
                .collect(),
        ),
        None => (Vec::new(), 0),
    };
    let range = format!("{base}..{branch}");
    let (unmerged, unmerged_count) = capped(git_lines(
        &target.repo_dir,
        &["log", "--format=%h %s", &range],
    )?);
    Ok(DeletePreview {
        branch: branch.to_string(),
        worktree_path: target.worktree,
        uncommitted,
        uncommitted_count,
        unmerged,
        unmerged_count,
    })
}

/// Removes the branch's worktree (forcing past uncommitted files, never past a lock) and then the
/// local branch (forcing past unmerged commits). The caller has decided the deletion is wanted.
pub fn delete_branch(
    project: &Project,
    base: &str,
    branch: &str,
) -> Result<BranchDeleted, BranchDeleteError> {
    let target = resolve(project, base, branch)?;
    let mut worktree_removed = false;
    if let Some(path) = &target.worktree {
        if path.is_dir() {
            let path_arg = path.to_string_lossy().into_owned();
            git_run(
                &target.repo_dir,
                &["worktree", "remove", "--force", &path_arg],
            )
            .map_err(BranchDeleteError::Git)?;
            worktree_removed = true;
        }
    }
    // Drops the record of a worktree whose directory is already gone, so git lets go of the branch.
    git_run(&target.repo_dir, &["worktree", "prune"]).map_err(BranchDeleteError::Git)?;
    if let Err(message) = git_run(&target.repo_dir, &["branch", "-D", branch]) {
        let message = if worktree_removed {
            format!("worktree removed, branch kept: {message}")
        } else {
            message
        };
        return Err(BranchDeleteError::Git(message));
    }
    Ok(BranchDeleted {
        branch: branch.to_string(),
        worktree_removed,
    })
}

fn resolve(project: &Project, base: &str, branch: &str) -> Result<Target, BranchDeleteError> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .ok_or(BranchDeleteError::NoActiveRepo)?;
    let repo_dir = Path::new(&project.workspace_root).join(repo.local_path().unwrap_or("."));
    let branches = list_local_branches(project).map_err(BranchDeleteError::Git)?;
    if !branches.iter().any(|name| name == branch) {
        return Err(BranchDeleteError::UnknownBranch(branch.to_string()));
    }
    let entries =
        list_worktrees(project, base).map_err(|error| BranchDeleteError::Git(error.to_string()))?;
    let checked_out_in_main = entries
        .iter()
        .any(|entry| entry.is_main && entry.branch.as_deref() == Some(branch));
    if let Some(reason) = delete_refusal(branch, base, checked_out_in_main) {
        return Err(BranchDeleteError::Refused {
            branch: branch.to_string(),
            reason,
        });
    }
    let worktree = entries
        .into_iter()
        .find(|entry| !entry.is_main && entry.branch.as_deref() == Some(branch))
        .map(|entry| entry.path);
    Ok(Target { repo_dir, worktree })
}

fn capped(lines: Vec<String>) -> (Vec<String>, usize) {
    let count = lines.len();
    (lines.into_iter().take(PREVIEW_LIST_LIMIT).collect(), count)
}

fn git_lines(dir: &Path, args: &[&str]) -> Result<Vec<String>, BranchDeleteError> {
    let stdout = git_output(dir, args).map_err(BranchDeleteError::Git)?;
    Ok(stdout
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

fn git_run(dir: &Path, args: &[&str]) -> Result<(), String> {
    git_output(dir, args).map(|_| ())
}

fn git_output(dir: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(if stderr.is_empty() {
        format!("`git {}` exited with {}", args.join(" "), output.status)
    } else {
        stderr
    })
}

#[cfg(test)]
#[path = "branch_delete_tests.rs"]
mod tests;
