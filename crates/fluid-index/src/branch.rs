//! Create or switch to a task's branch in the active repo. This is the only git write in the
//! read-only index layer, so it refuses to run over uncommitted work instead of carrying it along.

use std::path::Path;

use fluid_core::{BranchStart, BranchStartError, Project};

use crate::git;

pub(crate) fn start_branch(
    project: &Project,
    branch: &str,
) -> Result<BranchStart, BranchStartError> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .ok_or(BranchStartError::NoActiveRepo)?;
    let dir = Path::new(&project.workspace_root).join(repo.local_path().unwrap_or("."));
    let valid = git::succeeds(&dir, &["check-ref-format", "--branch", branch]).unwrap_or(false);
    if !valid {
        return Err(BranchStartError::InvalidName(branch.to_string()));
    }
    // Untracked files do not block: git refuses to overwrite them, and project files are often untracked.
    let status = git::text(&dir, &["status", "--porcelain", "--untracked-files=no"])?;
    if !status.is_empty() {
        return Err(BranchStartError::Dirty);
    }
    let exists = git::succeeds(
        &dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )?;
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
