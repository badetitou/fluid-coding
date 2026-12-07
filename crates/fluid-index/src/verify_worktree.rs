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
    /// Git's own directory for this worktree, recorded before anyone else could touch the worktree's `.git`
    /// file. Every later read of the worktree is pinned to it (`verify_audit`).
    pub(crate) admin: PathBuf,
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
        let mut created = Self {
            repo: repo.to_path_buf(),
            path: path.to_path_buf(),
            admin: PathBuf::new(),
            removed: false,
        };
        // On failure `created` drops and removes the half-made worktree.
        let admin = git::text(path, &["rev-parse", "--absolute-git-dir"])?;
        created.admin = PathBuf::from(admin.trim());
        Ok(created)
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

/// Whether process `pid` is alive (`kill(pid, 0)`; EPERM means it exists but is not ours, so alive;
/// elsewhere than unix everything is assumed alive and nothing is swept).
fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        let Ok(pid) = libc::pid_t::try_from(pid) else {
            return true;
        };
        // SAFETY: signal 0 only checks that the process exists; no signal is sent.
        let ret = unsafe { libc::kill(pid, 0) };
        ret == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        true
    }
}

/// Removes the scratch directories a crashed run left: `run-<pid>` directories whose process is dead, or
/// is this one (the caller holds the project's "one verification at a time" lock, so none of ours is in
/// flight), never those of another live server process. Then prunes git's records in `repo_dir`.
pub fn sweep_scratch(scratch_dir: &Path, repo_dir: &Path) {
    let root = scratch_root(scratch_dir);
    // A root that is a symlink is somebody's doing: never walk or delete through it.
    match std::fs::symlink_metadata(&root) {
        Ok(meta) if meta.file_type().is_symlink() => {
            tracing::warn!(root = %root.display(), "verify: scratch root is a symlink, not swept");
            return;
        }
        Err(_) => return,
        Ok(_) => {}
    }
    let own = std::process::id();
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Only `run-<digits>`: anything else in there is not ours to delete.
            let Some(pid) = name
                .strip_prefix("run-")
                .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|digits| digits.parse::<u32>().ok())
            else {
                continue;
            };
            let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_dir && (pid == own || !alive(pid)) {
                if let Err(error) = std::fs::remove_dir_all(entry.path()) {
                    tracing::warn!(%error, path = %entry.path().display(), "verify: stale scratch left behind");
                }
            }
        }
    }
    let _ = git::run(repo_dir, &["worktree", "prune"]);
}

#[cfg(test)]
#[path = "verify_worktree_tests.rs"]
mod tests;
