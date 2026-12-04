//! Branches of the active repo that can be reviewed, and the worktree a branch is reviewed from.
//! Reviewing never checks a branch out in the main checkout: the branch gets its own worktree under
//! `.fluid-coding/worktrees/`, the same place task runs use.

use std::path::Path;

use fluid_core::{BranchListError, Project, WorktreeStartError};

use crate::{git, worktree::start_task_worktree};

/// Names of the local branches of the active repo, sorted.
pub(crate) fn list_local_branches(project: &Project) -> Result<Vec<String>, BranchListError> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .ok_or(BranchListError::NoActiveRepo)?;
    let dir = Path::new(&project.workspace_root).join(repo.local_path().unwrap_or("."));
    let names = git::text(
        &dir,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
    )?;
    Ok(parse_branch_names(&names))
}

/// Returns the worktree directory for `branch`, creating it from the branch when none exists yet.
/// The branch must exist and must not be checked out in the main checkout, which the caller checks.
pub(crate) fn review_worktree(
    project: &Project,
    branch: &str,
) -> Result<std::path::PathBuf, WorktreeStartError> {
    let key = format!("branch:{branch}");
    start_task_worktree(project, &key, branch).map(|worktree| worktree.path)
}

fn parse_branch_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::parse_branch_names;

    #[test]
    fn branch_names_are_sorted_and_unique() {
        let names = parse_branch_names("main\n\nfeature/x\nmain\n  12-fix  \n");
        assert_eq!(names, ["12-fix", "feature/x", "main"]);
    }
}
