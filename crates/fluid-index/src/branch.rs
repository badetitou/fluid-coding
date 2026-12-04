//! Create or switch to a task's branch in the active repo. This is the only git write in the
//! read-only index layer, so it refuses to run over uncommitted work instead of carrying it along.

use fluid_core::{BranchStart, BranchStartError, Project};

use crate::git;

pub(crate) fn start_branch(
    project: &Project,
    branch: &str,
) -> Result<BranchStart, BranchStartError> {
    let dir = git::active_repo_dir(project).ok_or(BranchStartError::NoActiveRepo)?;
    if !git::valid_branch_name(None, &dir, branch)? {
        return Err(BranchStartError::InvalidName(branch.to_string()));
    }
    // Untracked files do not block: git refuses to overwrite them, and project files are often untracked.
    let status = git::text(&dir, &["status", "--porcelain", "--untracked-files=no"])?;
    if !status.is_empty() {
        return Err(BranchStartError::Dirty);
    }
    let exists = git::branch_exists(&dir, branch)?;
    let args: Vec<&str> = if exists {
        vec!["switch", branch]
    } else {
        vec!["switch", "-c", branch]
    };
    git::run(&dir, &args)?;
    Ok(BranchStart {
        branch: branch.to_string(),
        created: !exists,
    })
}

#[cfg(test)]
#[path = "branch_tests.rs"]
mod tests;
