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
        // Fail closed: whatever is already at the path (a directory or link an agent prepared) is
        // never adopted as the worktree.
        if std::fs::symlink_metadata(path).is_ok() {
            return Err(GitError::Failed {
                args: "worktree add".into(),
                code: None,
                stderr: format!("{} already exists", path.display()),
                stdout: String::new(),
            });
        }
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

/// Whether process `pid` is alive (`kill -0`; unix only, elsewhere assumed alive so nothing is swept).
fn alive(pid: u32) -> bool {
    if !cfg!(unix) {
        return true;
    }
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Removes the scratch directories a crashed run left: `run-<pid>` directories whose process is dead, or
/// is this one (the caller holds the project's "one verification at a time" lock, so none of ours is in
/// flight), never those of another live server process. Then prunes git's records in `repo_dir`.
pub fn sweep_scratch(scratch_dir: &Path, repo_dir: &Path) {
    let root = scratch_root(scratch_dir);
    let own = std::process::id();
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let pid = name
                .strip_prefix("run-")
                .and_then(|n| n.parse::<u32>().ok());
            let stale = match pid {
                Some(pid) => pid == own || !alive(pid),
                None => true,
            };
            if stale {
                if let Err(error) = std::fs::remove_dir_all(entry.path()) {
                    tracing::warn!(%error, path = %entry.path().display(), "verify: stale scratch left behind");
                }
            }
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
    /// True for a new file that `.gitignore` hides (or a directory of them): plain `git status` would
    /// not show it, so the agent could smuggle it past a "new files" check.
    pub ignored: bool,
}

/// What differs from HEAD in `dir`: new, edited, deleted and renamed files, and ignored ones.
pub fn changed_files(dir: &Path) -> Result<Vec<ChangedFile>, GitError> {
    let raw = git::text(
        dir,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignored=matching",
        ],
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
            tracked: !status.starts_with("??") && !status.starts_with("!!"),
            ignored: status.starts_with("!!"),
        });
    }
    Ok(found)
}

#[cfg(test)]
#[path = "verify_worktree_tests.rs"]
mod tests;
