//! Scratch worktrees for finding verification (#296): a detached worktree of one revision, under
//! `.fluid-coding/verify/`, never the user's checkout. The guard removes it when dropped, so a
//! timeout, a cancelled request or a panic leaves nothing behind; a crash is cleaned by `sweep`.

use std::path::{Path, PathBuf};

use fluid_core::GitError;

use crate::git;

/// Where scratch worktrees of one repo live.
pub fn scratch_root(repo_dir: &Path) -> PathBuf {
    repo_dir.join(".fluid-coding").join("verify")
}

/// The commit `rev` names in `dir`. A name that starts with `-` is refused, never passed to git.
pub fn resolve_commit(dir: &Path, rev: &str) -> Result<String, GitError> {
    if rev.is_empty() || rev.starts_with('-') {
        return Err(GitError::Failed {
            args: "rev-parse".into(),
            code: None,
            stderr: format!("`{rev}` is not a revision"),
            stdout: String::new(),
        });
    }
    git::text(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ],
    )
    .map(|text| text.trim().to_string())
}

/// A detached worktree that is removed on drop.
#[derive(Debug)]
pub struct ScratchWorktree {
    repo: PathBuf,
    path: PathBuf,
    removed: bool,
}

impl ScratchWorktree {
    /// Adds a detached worktree of the commit `rev` at `path` (its parent is created).
    pub fn add(repo: &Path, path: &Path, rev: &str) -> Result<Self, GitError> {
        let commit = resolve_commit(repo, rev)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| GitError::Spawn(error.to_string()))?;
        }
        let target = path.to_string_lossy().into_owned();
        git::run(
            repo,
            &["worktree", "add", "--detach", "-q", &target, &commit],
        )?;
        Ok(Self {
            repo: repo.to_path_buf(),
            path: path.to_path_buf(),
            removed: false,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Removes the worktree and its directory; logged, never a panic. Safe to call twice.
    pub fn remove(&mut self) {
        if self.removed {
            return;
        }
        self.removed = true;
        let target = self.path.to_string_lossy().into_owned();
        if let Err(error) = git::run(&self.repo, &["worktree", "remove", "--force", &target]) {
            tracing::warn!(%error, path = %self.path.display(), "scratch worktree: git remove failed");
        }
        if self.path.exists() {
            if let Err(error) = std::fs::remove_dir_all(&self.path) {
                tracing::warn!(%error, path = %self.path.display(), "scratch worktree: directory left behind");
            }
            let _ = git::run(&self.repo, &["worktree", "prune"]);
        }
    }
}

impl Drop for ScratchWorktree {
    fn drop(&mut self) {
        self.remove();
    }
}

/// Removes every scratch worktree a crashed run left under the repo's scratch root, then prunes git's
/// records. The caller holds the "one verification at a time" lock.
pub fn sweep_scratch(repo_dir: &Path) {
    let root = scratch_root(repo_dir);
    if root.is_dir() {
        if let Err(error) = std::fs::remove_dir_all(&root) {
            tracing::warn!(%error, root = %root.display(), "verify: stale scratch left behind");
        }
    }
    let _ = git::run(repo_dir, &["worktree", "prune"]);
}

/// A file the working tree differs on, relative to the worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: String,
    /// True for a file git already tracks (an edit), false for a new one.
    pub tracked: bool,
}

/// What differs from HEAD in `dir`: new, edited, deleted and renamed files (ignored files excluded).
pub fn changed_files(dir: &Path) -> Result<Vec<ChangedFile>, GitError> {
    let raw = git::text(
        dir,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    let mut found = Vec::new();
    let mut parts = raw.split('\0').filter(|part| !part.is_empty());
    while let Some(entry) = parts.next() {
        let (status, path) = entry.split_at(entry.len().min(3));
        if status.starts_with(['R', 'C']) || status[..status.len().min(2)].contains(['R', 'C']) {
            parts.next(); // the old name of a rename or copy
        }
        found.push(ChangedFile {
            path: path.to_string(),
            tracked: !status.starts_with("??"),
        });
    }
    Ok(found)
}

#[cfg(test)]
#[path = "verify_worktree_tests.rs"]
mod tests;
