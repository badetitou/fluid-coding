//! One git worktree per task. Starting work never checks out the task branch in the main checkout:
//! uncommitted work stays where it is and the agent runs in its own directory.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use fluid_core::Project;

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
pub enum WorktreeStartError {
    InvalidName(String),
    NoActiveRepo,
    Io(String),
    Git(String),
}

impl std::fmt::Display for WorktreeStartError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidName(name) => write!(formatter, "`{name}` is not a valid branch name"),
            Self::NoActiveRepo => write!(formatter, "no active repo to create the worktree in"),
            Self::Io(message) => write!(formatter, "filesystem error: {message}"),
            Self::Git(message) => write!(formatter, "git failed: {message}"),
        }
    }
}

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
pub fn existing_task_worktree(project: &Project, key: &str) -> Option<PathBuf> {
    let (_, path) = task_worktree_path(project, key).ok()?;
    path.is_dir().then_some(path)
}

/// Creates or reuses `.fluid-coding/worktrees/<sanitized-key>-<fingerprint>/` for the task's branch.
/// The task key is sanitised and fingerprinted so keys like `local:1` and
/// `github:owner/repo#1` cannot collide or escape the workspace.
pub fn start_task_worktree(
    project: &Project,
    key: &str,
    branch: &str,
) -> Result<TaskWorktree, WorktreeStartError> {
    let (repo_dir, path) = task_worktree_path(project, key)?;
    let valid = git(&repo_dir, &["check-ref-format", "--branch", branch])
        .map(|output| output.status.success())
        .unwrap_or(false);
    if !valid {
        return Err(WorktreeStartError::InvalidName(branch.to_string()));
    }
    let branch_exists = git(
        &repo_dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )?
    .status
    .success();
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
    let output = git(&repo_dir, &args)?;
    if !output.status.success() {
        return Err(WorktreeStartError::Git(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    Ok(TaskWorktree {
        branch: branch.to_string(),
        path,
        created: !branch_exists,
        reused: false,
    })
}

fn reuse(path: &Path, branch: &str) -> Result<TaskWorktree, WorktreeStartError> {
    if !path.join(".git").exists() {
        return Err(WorktreeStartError::Git(format!(
            "`{}` already exists and is not a git worktree",
            path.display()
        )));
    }
    let output = git(path, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let current = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !output.status.success() || current != branch {
        return Err(WorktreeStartError::Git(format!(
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

struct GitOutput {
    status: std::process::ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn git(dir: &Path, args: &[&str]) -> Result<GitOutput, WorktreeStartError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|error| WorktreeStartError::Git(error.to_string()))?;
    Ok(GitOutput {
        status: output.status,
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

#[cfg(test)]
#[path = "worktree_tests.rs"]
mod tests;
