//! Publishes a task branch to `origin` and names the branch a pull request should target. Pushing is
//! the only network write here; git's own message is returned when it refuses.

use std::{path::PathBuf, process::Command};

use fluid_core::Project;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushError {
    NoActiveRepo,
    /// The branch does not exist in the repo.
    UnknownBranch(String),
    /// git refused the push (no remote, auth, non-fast-forward, ...).
    Git(String),
}

impl std::fmt::Display for PushError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoActiveRepo => write!(formatter, "no active repo to push from"),
            Self::UnknownBranch(branch) => write!(formatter, "branch `{branch}` does not exist"),
            Self::Git(message) => write!(formatter, "git could not push: {message}"),
        }
    }
}

fn repo_dir(project: &Project) -> Option<PathBuf> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)?;
    Some(PathBuf::from(&project.workspace_root).join(repo.local_path().unwrap_or(".")))
}

fn git(dir: &PathBuf, args: &[&str]) -> Result<std::process::Output, PushError> {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        // A credential prompt would hang the request; a missing credential must fail instead.
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(args)
        .output()
        .map_err(|error| PushError::Git(error.to_string()))
}

fn message(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if stderr.is_empty() {
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    } else {
        stderr
    }
}

/// Pushes `branch` to `origin` and sets it as upstream. Never forces: a diverged remote branch is
/// reported, not overwritten.
pub fn push_branch(project: &Project, branch: &str) -> Result<(), PushError> {
    let dir = repo_dir(project).ok_or(PushError::NoActiveRepo)?;
    let full_ref = format!("refs/heads/{branch}");
    if !git(&dir, &["rev-parse", "--verify", "--quiet", &full_ref])?
        .status
        .success()
    {
        return Err(PushError::UnknownBranch(branch.to_string()));
    }
    let output = git(&dir, &["push", "--set-upstream", "origin", &full_ref])?;
    if output.status.success() {
        Ok(())
    } else {
        Err(PushError::Git(message(&output)))
    }
}

/// The branch a pull request targets: the repo's declared default branch, else the branch the main
/// checkout is on (the one a local merge would land in), else `main`.
pub fn pull_request_base(project: &Project) -> String {
    let declared = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .and_then(|repo| repo.default_branch.clone())
        .filter(|name| !name.trim().is_empty());
    declared
        .or_else(|| {
            let dir = repo_dir(project)?;
            let output = git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]).ok()?;
            let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
            (output.status.success() && !name.is_empty() && name != "HEAD").then_some(name)
        })
        .unwrap_or_else(|| "main".to_string())
}

#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
