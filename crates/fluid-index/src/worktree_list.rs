//! Read-only listing of the git worktrees of the active repo, for the shell's worktree switcher.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use fluid_core::Project;

use crate::worktree::worktree_name;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeEntry {
    pub path: PathBuf,
    /// `None` for a detached HEAD.
    pub branch: Option<String>,
    /// Commits ahead of the base branch; `None` when the base or HEAD cannot be resolved.
    pub ahead: Option<u32>,
    /// True for the repo's own checkout (always the first entry git reports).
    pub is_main: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeListError {
    NoActiveRepo,
    Git(String),
}

impl std::fmt::Display for WorktreeListError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoActiveRepo => write!(formatter, "no active repo to list worktrees for"),
            Self::Git(message) => write!(formatter, "git failed: {message}"),
        }
    }
}

pub fn list_worktrees(
    project: &Project,
    base: &str,
) -> Result<Vec<WorktreeEntry>, WorktreeListError> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .ok_or(WorktreeListError::NoActiveRepo)?;
    let dir = Path::new(&project.workspace_root).join(repo.local_path().unwrap_or("."));
    let output = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["worktree", "list", "--porcelain"])
        .output()
        .map_err(|error| WorktreeListError::Git(error.to_string()))?;
    if !output.status.success() {
        return Err(WorktreeListError::Git(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    let mut entries = parse_porcelain(&String::from_utf8_lossy(&output.stdout));
    for entry in &mut entries {
        entry.ahead = ahead(&entry.path, base);
    }
    Ok(entries)
}

/// The task whose worktree directory is `path`, if it lives under `.fluid-coding/worktrees/`. The
/// directory name is a sanitised, fingerprinted key, so it is matched against known keys rather than
/// parsed back.
pub fn linked_task_key<'a>(
    path: &Path,
    keys: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let name = path.file_name()?.to_str()?;
    let parent = path.parent()?;
    if parent.file_name()? != "worktrees" || parent.parent()?.file_name()? != ".fluid-coding" {
        return None;
    }
    keys.into_iter().find(|key| worktree_name(key) == name)
}

fn ahead(dir: &Path, base: &str) -> Option<u32> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-list", "--count", &format!("{base}..HEAD")])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

fn parse_porcelain(text: &str) -> Vec<WorktreeEntry> {
    let mut entries: Vec<WorktreeEntry> = Vec::new();
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            entries.push(WorktreeEntry {
                path: PathBuf::from(path),
                branch: None,
                ahead: None,
                is_main: entries.is_empty(),
            });
        } else if let (Some(branch), Some(entry)) =
            (line.strip_prefix("branch "), entries.last_mut())
        {
            entry.branch = Some(
                branch
                    .strip_prefix("refs/heads/")
                    .unwrap_or(branch)
                    .to_string(),
            );
        }
    }
    entries
}

#[cfg(test)]
#[path = "worktree_list_tests.rs"]
mod tests;
