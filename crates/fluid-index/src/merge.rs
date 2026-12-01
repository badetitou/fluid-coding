//! Merges a task branch into the active repo's main checkout (the branch it has checked out). A merge
//! that conflicts is aborted, so the checkout is left as it was before the call.

use std::{path::Path, process::Command};

use fluid_core::Project;

/// How many uncommitted paths a refusal lists.
const DIRTY_LIST_LIMIT: usize = 20;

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
    Git(String),
}

impl std::fmt::Display for MergeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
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
            Self::Git(message) => write!(formatter, "git could not merge: {message}"),
        }
    }
}

/// Merges `branch` into the checkout's current branch with a merge commit (`--no-ff`), so the task
/// stays visible in the history. Conflicts or a refused merge are aborted and reported.
pub fn merge_branch(project: &Project, branch: &str) -> Result<(), MergeError> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .ok_or(MergeError::NoActiveRepo)?;
    let dir = Path::new(&project.workspace_root).join(repo.local_path().unwrap_or("."));
    let full_ref = format!("refs/heads/{branch}");
    let exists = git(&dir, &["rev-parse", "--verify", "--quiet", &full_ref])
        .map_err(MergeError::Git)?
        .status
        .success();
    if !exists {
        return Err(MergeError::UnknownBranch(branch.to_string()));
    }
    if merge_in_progress(&dir) {
        return Err(MergeError::MergeInProgress);
    }
    let dirty = dirty_files(&dir)?;
    if !dirty.is_empty() {
        return Err(MergeError::DirtyMain(dirty));
    }
    let output =
        git(&dir, &["merge", "--no-ff", "--no-edit", &full_ref]).map_err(MergeError::Git)?;
    if output.status.success() {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let message = if message.is_empty() {
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    } else {
        message
    };
    if merge_in_progress(&dir) {
        // Only a conflicted merge leaves MERGE_HEAD behind; abort it to restore the checkout.
        let _ = git(&dir, &["merge", "--abort"]);
    }
    Err(MergeError::Git(message))
}

/// Tracked files with uncommitted changes, capped so a huge checkout stays a short alert.
fn dirty_files(dir: &Path) -> Result<Vec<String>, MergeError> {
    let output =
        git(dir, &["status", "--porcelain", "--untracked-files=no"]).map_err(MergeError::Git)?;
    if !output.status.success() {
        return Err(MergeError::Git(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.get(3..))
        .take(DIRTY_LIST_LIMIT)
        .map(str::to_string)
        .collect())
}

fn merge_in_progress(dir: &Path) -> bool {
    git(dir, &["rev-parse", "--verify", "--quiet", "MERGE_HEAD"])
        .map(|output| output.status.success())
        .unwrap_or(false)
}

struct GitOutput {
    status: std::process::ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn git(dir: &Path, args: &[&str]) -> Result<GitOutput, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    Ok(GitOutput {
        status: output.status,
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
