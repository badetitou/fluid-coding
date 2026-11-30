//! Read-only baseline indexing for the Analysis delta.
//!
//! A baseline is the same configured project at a git commit: the tracked tree is exported into a
//! temporary directory with `git archive`, indexed with the same plugins and handed to the same
//! analysis engine as the live graph. No worktree is added, no checkout is touched, and a missing
//! git or unreadable ref is an error rather than invented counts. The caller shows no delta when
//! this fails. See ADR-0039.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use fluid_core::{Project, Repo, validate_relative_path};

use crate::{IndexError, ModelAnalysis, analyze};

/// The analysis of a committed tree, with the ref actually used for the comparison.
#[derive(Debug, Clone)]
pub struct BaselineAnalysis {
    pub analysis: ModelAnalysis,
    pub reference: String,
    pub commit: String,
}

/// Index `reference` in a temporary copy and run the canonical analysis on that graph.
pub fn analyze_at(project: &Project, reference: &str) -> Result<BaselineAnalysis, IndexError> {
    if !safe_ref(reference) {
        return Err(IndexError::Baseline(format!("unsafe ref `{reference}`")));
    }
    let commit = resolve_commit(project, reference)?;
    let tree = TempTree::new(project)?;
    for (index, repo) in project.repos.iter().enumerate() {
        tree.export(project, repo, index, &commit)?;
    }

    let mut baseline_project = project.clone();
    baseline_project.workspace_root = tree.root.to_string_lossy().into_owned();
    // Tags, tasks and changes of the temporary tree are irrelevant here: only its graph feeds the
    // comparison. Reuse `load` so keys, plugins and path scopes cannot drift from the live side.
    let data = crate::load(&baseline_project)?;
    Ok(BaselineAnalysis {
        analysis: analyze(&data.graph),
        reference: reference.to_string(),
        commit,
    })
}

/// Only simple branch/tag names and `HEAD`/`origin/<branch>` reach git as a ref argument.
fn safe_ref(reference: &str) -> bool {
    !reference.is_empty()
        && !reference.starts_with(['-', '/'])
        && !reference.contains("..")
        && !reference.ends_with(".lock")
        && reference
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._/-".contains(&byte))
}

fn repo_dir(project: &Project) -> Option<PathBuf> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .or_else(|| project.repos.first())?;
    Some(Path::new(&project.workspace_root).join(repo.local_path().unwrap_or(".")))
}

/// Resolve a branch name through the conventional remote tracking ref, then locally.
fn resolve_commit(project: &Project, reference: &str) -> Result<String, IndexError> {
    let dir = repo_dir(project).ok_or_else(|| {
        IndexError::Baseline("project has no repository to resolve the baseline".into())
    })?;
    // A PR/MR target is a remote branch: prefer the tracking ref so a stale local branch cannot
    // masquerade as the merge base. `HEAD` has no remote counterpart.
    let candidates = if reference == "HEAD" || reference.starts_with("origin/") {
        vec![reference.to_string()]
    } else {
        vec![format!("origin/{reference}"), reference.to_string()]
    };
    for candidate in candidates {
        if !safe_ref(&candidate) {
            continue;
        }
        let output = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["rev-parse", "--verify", "--quiet"])
            .arg(format!("{candidate}^{{commit}}"))
            .output()
            .map_err(|error| IndexError::Baseline(format!("git unavailable: {error}")))?;
        if output.status.success() {
            let commit = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !commit.is_empty() {
                return Ok(commit);
            }
        }
    }
    Err(IndexError::Baseline(format!(
        "cannot resolve baseline ref `{reference}` in the active repository"
    )))
}

/// A disposable checkout of tracked files. Dropping it removes every extracted file.
struct TempTree {
    root: PathBuf,
}

impl TempTree {
    fn new(project: &Project) -> Result<Self, IndexError> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "fluid-baseline-{}-{nanos}-{unique}",
            std::process::id()
        ));
        fs::create_dir(&root).map_err(|source| IndexError::WorkspaceIo {
            path: root.to_string_lossy().into_owned(),
            source,
        })?;
        let tree = Self { root };
        for repo in &project.repos {
            if let Some(path) = &repo.path {
                validate_relative_path(path, true, "repo.path")?;
            }
            fs::create_dir_all(tree.root.join(repo.local_path().unwrap_or("."))).map_err(
                |source| IndexError::RepoIo {
                    repo: repo.key.clone(),
                    source,
                },
            )?;
        }
        Ok(tree)
    }

    fn export(
        &self,
        project: &Project,
        repo: &Repo,
        index: usize,
        commit: &str,
    ) -> Result<(), IndexError> {
        let source = Path::new(&project.workspace_root).join(repo.local_path().unwrap_or("."));
        let archive = self.root.join(format!(".baseline-{index}.tar"));
        let git = Command::new("git")
            .arg("-C")
            .arg(&source)
            .args(["archive", "--format=tar", "-o"])
            .arg(&archive)
            .arg(commit)
            .output()
            .map_err(|error| IndexError::Baseline(format!("git unavailable: {error}")))?;
        if !git.status.success() {
            return Err(IndexError::Baseline(format!(
                "git archive failed for repo `{}`: {}",
                repo.key,
                String::from_utf8_lossy(&git.stderr).trim()
            )));
        }
        let target = self.root.join(repo.local_path().unwrap_or("."));
        let tar = Command::new("tar")
            .arg("-xf")
            .arg(&archive)
            .arg("-C")
            .arg(&target)
            .output()
            .map_err(|error| IndexError::Baseline(format!("tar unavailable: {error}")))?;
        if !tar.status.success() {
            return Err(IndexError::Baseline(format!(
                "tar extraction failed for repo `{}`: {}",
                repo.key,
                String::from_utf8_lossy(&tar.stderr).trim()
            )));
        }
        Ok(())
    }
}

impl Drop for TempTree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[cfg(test)]
#[path = "baseline_tests.rs"]
mod tests;
