//! Publishes a task branch to `origin` and names the branch a pull request should target. Pushing is
//! the only network write here; git's own message is returned when it refuses.

use fluid_core::{Project, PushError};

use crate::git;

/// Pushes `branch` to `origin` and sets it as upstream. Never forces: a diverged remote branch is
/// reported, not overwritten.
pub(crate) fn push_branch(project: &Project, branch: &str) -> Result<(), PushError> {
    let dir = git::active_repo_dir(project).ok_or(PushError::NoActiveRepo)?;
    let full_ref = format!("refs/heads/{branch}");
    if !git::branch_exists(&dir, branch)? {
        return Err(PushError::UnknownBranch(branch.to_string()));
    }
    // A credential prompt would hang the request; a missing credential must fail instead.
    git::run_with(
        &dir,
        &["push", "--set-upstream", "origin", &full_ref],
        &[("GIT_TERMINAL_PROMPT", "0")],
    )?;
    Ok(())
}

/// Base used when the repo's default branch cannot be found: the name every repo was created with.
pub const DEFAULT_BASE: &str = "main";

/// The shared base for pull requests and branch diffs: the repo's declared default branch, else the
/// branch the main checkout is on (the one a local merge would land in), else [`DEFAULT_BASE`].
/// The last fallback is logged, since a diff against the wrong base is silently misleading.
pub(crate) fn pull_request_base(project: &Project) -> String {
    let declared = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .and_then(|repo| repo.default_branch.clone())
        .filter(|name| !name.trim().is_empty());
    declared
        .or_else(|| {
            let dir = git::active_repo_dir(project)?;
            git::line(&dir, &["rev-parse", "--abbrev-ref", "HEAD"])
                .ok()
                .flatten()
                .filter(|name| name != "HEAD")
        })
        .unwrap_or_else(|| {
            tracing::warn!(
                project = %project.id,
                base = DEFAULT_BASE,
                "no default branch found for the active repo; using the fallback base"
            );
            DEFAULT_BASE.to_string()
        })
}

#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
