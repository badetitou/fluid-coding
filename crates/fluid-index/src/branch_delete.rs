//! Deletes a local branch and its worktree from the branch selector. The remote is never touched and
//! nothing is recoverable afterwards. Git runs here; the refusal rule lives in `fluid-core`.

use std::path::PathBuf;

use fluid_core::{
    BranchDeleteError, BranchDeleted, BranchListError, DeletePreview, IssueBranchCleanup,
    IssueCleanupError, IssueCleanupFacts, IssueCleanupVerdict, PREVIEW_LIST_LIMIT, Project,
    WorktreeListError, delete_refusal, issue_cleanup_verdict,
};

use crate::{git, review_targets::list_local_branches, worktree_list::list_worktrees};

struct Target {
    repo_dir: PathBuf,
    worktree: Option<PathBuf>,
}

/// What deleting `branch` would remove, without changing anything.
pub(crate) fn preview_branch_delete(
    project: &Project,
    base: &str,
    branch: &str,
) -> Result<DeletePreview, BranchDeleteError> {
    let target = resolve(project, base, branch)?;
    let (uncommitted, uncommitted_count) = match &target.worktree {
        Some(path) => capped(
            git::lines(path, &["status", "--porcelain"])?
                .into_iter()
                // `XY path`: the status code is not part of the list shown to the user.
                .map(|line| line.get(3..).unwrap_or(&line).to_string())
                .collect(),
        ),
        None => (Vec::new(), 0),
    };
    let range = format!("{base}..{branch}");
    let (unmerged, unmerged_count) = capped(git::lines(
        &target.repo_dir,
        &["log", "--format=%h %s", &range],
    )?);
    Ok(DeletePreview {
        branch: branch.to_string(),
        worktree_path: target.worktree,
        uncommitted,
        uncommitted_count,
        unmerged,
        unmerged_count,
    })
}

/// Removes the branch's worktree (forcing past uncommitted files, never past a lock) and then the
/// local branch (forcing past unmerged commits). The caller has decided the deletion is wanted.
pub(crate) fn delete_branch(
    project: &Project,
    base: &str,
    branch: &str,
) -> Result<BranchDeleted, BranchDeleteError> {
    let target = resolve(project, base, branch)?;
    let mut worktree_removed = false;
    if let Some(path) = &target.worktree {
        if path.is_dir() {
            let path_arg = path.to_string_lossy().into_owned();
            git::run(
                &target.repo_dir,
                &["worktree", "remove", "--force", &path_arg],
            )?;
            worktree_removed = true;
        }
    }
    // Drops the record of a worktree whose directory is already gone, so git lets go of the branch.
    git::run(&target.repo_dir, &["worktree", "prune"])?;
    if let Err(error) = git::run(&target.repo_dir, &["branch", "-D", branch]) {
        return Err(if worktree_removed {
            BranchDeleteError::BranchKept(error)
        } else {
            BranchDeleteError::Git(error)
        });
    }
    Ok(BranchDeleted {
        branch: branch.to_string(),
        worktree_removed,
    })
}

/// Cleans up the branch of a closed issue (#391). The worktree is removed without `--force`, so git
/// itself refuses a dirty or locked one; the branch is deleted only after it was confirmed merged.
/// A branch with no worktree is left alone.
pub(crate) fn cleanup_issue_branch(
    project: &Project,
    base: &str,
    branch: &str,
) -> Result<IssueBranchCleanup, IssueCleanupError> {
    let repo_dir = git::active_repo_dir(project).ok_or(IssueCleanupError::NoActiveRepo)?;
    let entries = list_worktrees(project, base).map_err(|error| match error {
        WorktreeListError::NoActiveRepo => IssueCleanupError::NoActiveRepo,
        WorktreeListError::Git(error) => IssueCleanupError::Git(error),
    })?;
    let checked_out_in_main = entries
        .iter()
        .any(|entry| entry.is_main && entry.branch.as_deref() == Some(branch));
    let Some(path) = entries
        .into_iter()
        .find(|entry| !entry.is_main && entry.branch.as_deref() == Some(branch))
        .map(|entry| entry.path)
    else {
        return Ok(IssueBranchCleanup::Nothing);
    };
    if !git::branch_exists(&repo_dir, base).map_err(IssueCleanupError::Git)? {
        return Err(IssueCleanupError::MissingBase(base.to_string()));
    }
    let uncommitted = git::lines(&path, &["status", "--porcelain"])
        .map_err(IssueCleanupError::Git)?
        .len();
    let merged = git::succeeds(&repo_dir, &["merge-base", "--is-ancestor", branch, base])
        .map_err(IssueCleanupError::Git)?;
    let facts = IssueCleanupFacts {
        has_worktree: true,
        refusal: delete_refusal(branch, base, checked_out_in_main),
        merged,
        uncommitted,
    };
    match issue_cleanup_verdict(&facts) {
        IssueCleanupVerdict::Nothing => Ok(IssueBranchCleanup::Nothing),
        IssueCleanupVerdict::Keep(reasons) => Ok(IssueBranchCleanup::Kept {
            branch: branch.to_string(),
            reasons,
        }),
        IssueCleanupVerdict::Remove => {
            let path_arg = path.to_string_lossy().into_owned();
            git::run(&repo_dir, &["worktree", "remove", &path_arg])
                .map_err(IssueCleanupError::Git)?;
            git::run(&repo_dir, &["worktree", "prune"]).map_err(IssueCleanupError::Git)?;
            git::run(&repo_dir, &["branch", "-D", branch]).map_err(IssueCleanupError::Git)?;
            Ok(IssueBranchCleanup::Removed {
                branch: branch.to_string(),
            })
        }
    }
}

fn resolve(project: &Project, base: &str, branch: &str) -> Result<Target, BranchDeleteError> {
    let repo_dir = git::active_repo_dir(project).ok_or(BranchDeleteError::NoActiveRepo)?;
    let branches = list_local_branches(project).map_err(|error| match error {
        BranchListError::NoActiveRepo => BranchDeleteError::NoActiveRepo,
        BranchListError::Git(error) => BranchDeleteError::Git(error),
    })?;
    if !branches.iter().any(|name| name == branch) {
        return Err(BranchDeleteError::UnknownBranch(branch.to_string()));
    }
    let entries = list_worktrees(project, base).map_err(|error| match error {
        WorktreeListError::NoActiveRepo => BranchDeleteError::NoActiveRepo,
        WorktreeListError::Git(error) => BranchDeleteError::Git(error),
    })?;
    let checked_out_in_main = entries
        .iter()
        .any(|entry| entry.is_main && entry.branch.as_deref() == Some(branch));
    if let Some(reason) = delete_refusal(branch, base, checked_out_in_main) {
        return Err(BranchDeleteError::Refused {
            branch: branch.to_string(),
            reason,
        });
    }
    let worktree = entries
        .into_iter()
        .find(|entry| !entry.is_main && entry.branch.as_deref() == Some(branch))
        .map(|entry| entry.path);
    Ok(Target { repo_dir, worktree })
}

fn capped(lines: Vec<String>) -> (Vec<String>, usize) {
    let count = lines.len();
    (lines.into_iter().take(PREVIEW_LIST_LIMIT).collect(), count)
}

#[cfg(test)]
#[path = "branch_delete_tests.rs"]
mod tests;
