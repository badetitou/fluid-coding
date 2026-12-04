//! One git worktree per task. Starting work never checks out the task branch in the main checkout:
//! uncommitted work stays where it is and the agent runs in its own directory.

use std::{
    fs,
    path::{Path, PathBuf},
};

use fluid_core::{Project, TaskWorktree, WorktreeStartError};

use crate::git;

/// Where a task's worktree lives (it may not exist yet): the canonical repo dir and the path.
fn task_worktree_path(
    project: &Project,
    key: &str,
) -> Result<(PathBuf, PathBuf), WorktreeStartError> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .ok_or(WorktreeStartError::NoActiveRepo)?;
    let repo_dir = Path::new(&project.workspace_root).join(repo.local_path().unwrap_or("."));
    let path = canonicalize(&repo_dir)?
        .join(".fluid-coding")
        .join("worktrees")
        .join(worktree_name(key));
    Ok((repo_dir, path))
}

/// Path of the task's worktree when it already exists on disk. Read-only: nothing is created, so
/// aggregate endpoints can ask without side effects.
pub(crate) fn existing_task_worktree(project: &Project, key: &str) -> Option<PathBuf> {
    let (_, path) = task_worktree_path(project, key).ok()?;
    path.is_dir().then_some(path)
}

/// Creates or reuses `.fluid-coding/worktrees/<sanitized-key>-<fingerprint>/` for the task's branch.
/// The task key is sanitised and fingerprinted so keys like `local:1` and
/// `github:owner/repo#1` cannot collide or escape the workspace.
pub(crate) fn start_task_worktree(
    project: &Project,
    key: &str,
    branch: &str,
) -> Result<TaskWorktree, WorktreeStartError> {
    let (repo_dir, path) = task_worktree_path(project, key)?;
    let valid =
        git::succeeds(&repo_dir, &["check-ref-format", "--branch", branch]).unwrap_or(false);
    if !valid {
        return Err(WorktreeStartError::InvalidName(branch.to_string()));
    }
    let branch_exists = git::succeeds(
        &repo_dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )?;
    if path.exists() {
        return reuse(&path, branch);
    }
    let parent = path
        .parent()
        .ok_or_else(|| WorktreeStartError::Io("worktree path has no parent".into()))?;
    fs::create_dir_all(parent).map_err(|error| WorktreeStartError::Io(error.to_string()))?;
    let path_arg = path.to_string_lossy().to_string();
    let args: Vec<&str> = if branch_exists {
        vec!["worktree", "add", "-q", &path_arg, branch]
    } else {
        vec!["worktree", "add", "-q", "-b", branch, &path_arg]
    };
    git::run(&repo_dir, &args)?;
    Ok(TaskWorktree {
        branch: branch.to_string(),
        path,
        created: !branch_exists,
        reused: false,
    })
}

fn reuse(path: &Path, branch: &str) -> Result<TaskWorktree, WorktreeStartError> {
    if !path.join(".git").exists() {
        return Err(WorktreeStartError::NotAWorktree(format!(
            "`{}` already exists and is not a git worktree",
            path.display()
        )));
    }
    let current = git::line(path, &["rev-parse", "--abbrev-ref", "HEAD"])?.unwrap_or_default();
    if current != branch {
        return Err(WorktreeStartError::NotAWorktree(format!(
            "worktree `{}` is on `{current}`, expected `{branch}`",
            path.display()
        )));
    }
    Ok(TaskWorktree {
        branch: branch.to_string(),
        path: path.to_path_buf(),
        created: false,
        reused: true,
    })
}

fn canonicalize(path: &Path) -> Result<PathBuf, WorktreeStartError> {
    fs::canonicalize(path).map_err(|error| WorktreeStartError::Io(error.to_string()))
}

pub(crate) fn worktree_name(key: &str) -> String {
    let stem: String = key
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' {
                byte as char
            } else {
                '-'
            }
        })
        .collect();
    let stem = stem.trim_matches('-');
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in key.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!(
        "{}-{hash:016x}",
        if stem.is_empty() { "task" } else { stem }
    )
}

#[cfg(test)]
#[path = "worktree_tests.rs"]
mod tests;
