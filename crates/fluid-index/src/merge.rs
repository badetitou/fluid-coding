//! Merges a task branch into the active repo's main checkout (the branch it has checked out). A merge
//! that conflicts is aborted, so the checkout is left as it was before the call.

use std::path::Path;

use fluid_core::{MergeError, Project};

use crate::git;

/// How many uncommitted paths a refusal lists.
const DIRTY_LIST_LIMIT: usize = 20;

/// Merges `branch` into the checkout's current branch with a merge commit (`--no-ff`), so the task
/// stays visible in the history. Conflicts or a refused merge are aborted and reported.
pub(crate) fn merge_branch(project: &Project, branch: &str) -> Result<(), MergeError> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .ok_or(MergeError::NoActiveRepo)?;
    let dir = Path::new(&project.workspace_root).join(repo.local_path().unwrap_or("."));
    let full_ref = format!("refs/heads/{branch}");
    if !git::succeeds(&dir, &["rev-parse", "--verify", "--quiet", &full_ref])? {
        return Err(MergeError::UnknownBranch(branch.to_string()));
    }
    if merge_in_progress(None, &dir)? {
        return Err(MergeError::MergeInProgress);
    }
    let dirty = dirty_files(&dir)?;
    if !dirty.is_empty() {
        return Err(MergeError::DirtyMain(dirty));
    }
    match git::run(&dir, &["merge", "--no-ff", "--no-edit", &full_ref]) {
        Ok(()) => Ok(()),
        Err(error) => {
            abort_if_conflicted(&dir);
            Err(MergeError::Git(error))
        }
    }
}

/// Only a conflicted merge leaves MERGE_HEAD behind; abort it to restore the checkout. The merge
/// error stays the one returned, so a failure here is logged, not swallowed.
fn abort_if_conflicted(dir: &Path) {
    match merge_in_progress(None, dir) {
        Ok(true) => {
            if let Err(error) = git::run(dir, &["merge", "--abort"]) {
                tracing::warn!(dir = %dir.display(), %error, "merge --abort failed; the checkout may still be mid-merge");
            }
        }
        Ok(false) => {}
        Err(error) => {
            tracing::warn!(dir = %dir.display(), %error, "could not tell whether the failed merge needs aborting");
        }
    }
}

/// Tracked files with uncommitted changes, capped so a huge checkout stays a short alert.
fn dirty_files(dir: &Path) -> Result<Vec<String>, MergeError> {
    let status = git::text(dir, &["status", "--porcelain", "--untracked-files=no"])?;
    Ok(status
        .lines()
        .filter_map(|line| line.get(3..))
        .take(DIRTY_LIST_LIMIT)
        .map(str::to_string)
        .collect())
}

/// `program` replaces `git` (tests inject a missing binary). A spawn failure is an error, not "no".
fn merge_in_progress(
    program: Option<&std::ffi::OsStr>,
    dir: &Path,
) -> Result<bool, fluid_core::GitError> {
    git::succeeds_with(
        program,
        dir,
        &["rev-parse", "--verify", "--quiet", "MERGE_HEAD"],
    )
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
