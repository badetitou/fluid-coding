//! What an agent left in its scratch worktree (#296). The agent may have rewritten the worktree's `.git`
//! file, so every read here is pinned to the admin directory recorded at creation, with a cleared
//! environment and git's command hooks (`core.fsmonitor`, `core.hooksPath`) switched off: reading the
//! worktree never runs anything the agent wrote and never sees the server's environment.

use std::{
    collections::HashSet,
    path::Path,
    process::{Command, Stdio},
};

use fluid_core::GitError;

use crate::verify_worktree::ScratchWorktree;

/// Reads one scratch worktree, pinned to its recorded admin directory. Owned, so it can move into a
/// blocking task while the guard stays with the caller.
#[derive(Debug, Clone)]
pub struct WorktreeReader {
    admin: std::path::PathBuf,
    path: std::path::PathBuf,
}

impl ScratchWorktree {
    pub fn reader(&self) -> WorktreeReader {
        WorktreeReader {
            admin: self.admin.clone(),
            path: self.path().to_path_buf(),
        }
    }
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

/// Entries the audit walk looks at before it gives up ("too large to audit" refuses the attempt).
const MAX_WALK: usize = 200_000;

impl WorktreeReader {
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn safe_git(&self, args: &[&str]) -> Result<String, GitError> {
        let mut command = Command::new("git");
        command
            .arg("--git-dir")
            .arg(&self.admin)
            .arg("--work-tree")
            .arg(self.path())
            .args([
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(self.path())
            .stdin(Stdio::null())
            .env_clear()
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        if let Some(path) = std::env::var_os("PATH") {
            command.env("PATH", path);
        }
        let output = command
            .output()
            .map_err(|error| GitError::Spawn(error.to_string()))?;
        if !output.status.success() {
            return Err(GitError::Failed {
                args: args.join(" "),
                code: output.status.code(),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
                stdout: String::new(),
            });
        }
        String::from_utf8(output.stdout).map_err(|_| GitError::NotUtf8 {
            args: args.join(" "),
        })
    }

    /// What differs from HEAD: new, edited, deleted and renamed files, and ignored ones.
    pub fn changed_files(&self) -> Result<Vec<ChangedFile>, GitError> {
        let raw = self.safe_git(&[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignored=matching",
        ])?;
        let mut found = Vec::new();
        let mut parts = raw.split('\0').filter(|part| !part.is_empty());
        while let Some(entry) = parts.next() {
            let (status, path) = entry.split_at(entry.len().min(3));
            if status[..status.len().min(2)].contains(['R', 'C']) {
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

    /// Why this worktree cannot be trusted to show what the agent wrote, or `None`. Git's view (`status`)
    /// misses files inside a submodule directory and changes to skip-worktree or assume-unchanged entries,
    /// so this also walks the filesystem: every file must be tracked or in `accepted` (the new test files
    /// `status` reported), and the index must carry no hidden-change flags.
    pub fn audit(&self, accepted: &[String]) -> Result<Option<String>, GitError> {
        let listed = self.safe_git(&["ls-files", "-v", "-z"])?;
        let mut known: HashSet<String> = accepted.iter().cloned().collect();
        for entry in listed.split('\0').filter(|entry| !entry.is_empty()) {
            let (flag, path) = entry.split_at(entry.len().min(2));
            if !flag.starts_with('H') {
                return Ok(Some(format!(
                    "the worktree has skip-worktree or assume-unchanged entries ({}), whose changes git does not show",
                    path.trim()
                )));
            }
            known.insert(path.to_string());
        }
        if !dot_git_is_intact(self.path(), &self.admin) {
            return Ok(Some(
                "the worktree's .git file was changed or removed".into(),
            ));
        }
        let mut seen = 0_usize;
        let mut extras = Vec::new();
        walk(self.path(), self.path(), &known, &mut seen, &mut extras);
        if seen > MAX_WALK {
            return Ok(Some("the worktree is too large to audit".into()));
        }
        Ok((!extras.is_empty()).then(|| {
            format!(
                "the worktree holds files git does not list: {}",
                extras
                    .iter()
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }))
    }
}

/// Collects files (and symlinks) under `dir` that are not in `known`; never follows a symlink and skips
/// the top-level `.git`. Fails closed: anything it cannot read or name is reported as an extra, so an I/O
/// error can never read as "nothing there".
fn walk(
    root: &Path,
    dir: &Path,
    known: &HashSet<String>,
    seen: &mut usize,
    extras: &mut Vec<String>,
) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            extras.push(format!("{} (unreadable: {error})", dir.display()));
            return;
        }
    };
    for entry in entries {
        *seen += 1;
        if *seen > MAX_WALK {
            return;
        }
        let Ok(entry) = entry else {
            extras.push(format!("an unreadable entry in {}", dir.display()));
            continue;
        };
        let path = entry.path();
        let Ok(relative) = path.strip_prefix(root) else {
            extras.push(format!("{} (outside the worktree)", path.display()));
            continue;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        let Ok(kind) = entry.file_type() else {
            extras.push(format!("{relative} (type unreadable)"));
            continue;
        };
        if kind.is_dir() {
            if relative != ".git" {
                walk(root, &path, known, seen, extras);
            }
        } else if relative != ".git" && !known.contains(&relative) {
            extras.push(relative);
        }
    }
}

/// The top-level `.git` must be a regular file naming exactly the recorded admin directory.
fn dot_git_is_intact(worktree: &Path, admin: &Path) -> bool {
    let dot_git = worktree.join(".git");
    let regular = std::fs::symlink_metadata(&dot_git).is_ok_and(|meta| meta.is_file());
    let named = std::fs::read_to_string(&dot_git)
        .ok()
        .and_then(|text| text.trim().strip_prefix("gitdir: ").map(str::to_string))
        .and_then(|path| std::fs::canonicalize(path).ok());
    regular && named.is_some() && named == std::fs::canonicalize(admin).ok()
}

#[cfg(test)]
#[path = "verify_audit_tests.rs"]
mod tests;
