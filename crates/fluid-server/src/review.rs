//! The branch under review. While a branch is selected, the shell's views (structure, code, changes)
//! read that branch's checkout, with changes measured against the base branch. The task board and
//! tags stay those of the main checkout: status moves and tag writes land there, so they are shared.

use std::{path::PathBuf, sync::Arc};

use fluid_core::Project;

use crate::{AppState, error::ApiError, workspace::WorkspaceSnapshot};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReviewTarget {
    pub(crate) branch: String,
    /// Worktree directory the branch is checked out in.
    pub(crate) path: PathBuf,
    /// Ref the branch is compared against, e.g. `main`.
    pub(crate) base: String,
}

/// Indexes the reviewed checkout and installs it as the workspace the views read. The board and tags
/// are copied from the current snapshot, under its write locks, so no write can be lost in between.
pub(crate) async fn install(
    state: &AppState,
    project: &Project,
    target: ReviewTarget,
) -> Result<(), ApiError> {
    let reviewed = reviewed_project(project, &target.path)?;
    let base = target.base.clone();
    let data = tokio::task::spawn_blocking(move || fluid_index::load_against(&reviewed, &base))
        .await
        .map_err(|error| ApiError::internal(format!("review indexing stopped: {error}")))?
        .map_err(|error| ApiError::internal(error.to_string()))?;
    let mut fields = fluid_index::DemoFields::from(data);
    fields.generation = format!("{}@review:{}", fields.generation, target.branch);

    let mut current = state.inner.workspace.write().await;
    let previous = current.clone();
    let tags = previous.tags.write().await;
    let tasks = previous.tasks.write().await;
    fields.tags = tags.values().cloned().collect();
    fields.tasks = tasks.values().cloned().collect();
    *current = Arc::new(WorkspaceSnapshot::new(fields, "real"));
    drop(tasks);
    drop(tags);
    drop(current);
    *state.inner.review.write().await = Some(target);
    Ok(())
}

/// Task whose worktree is under review, when the target is a task worktree. Session analysis uses it
/// to scope traces to the run that produced this branch.
pub(crate) async fn reviewed_task_key(state: &AppState) -> Option<String> {
    let target = state.inner.review.read().await.clone()?;
    let workspace = state.workspace().await;
    let keys: Vec<String> = workspace
        .tasks
        .read()
        .await
        .values()
        .map(|task| task.key.clone())
        .collect();
    fluid_index::linked_task_key(&target.path, keys.iter().map(String::as_str)).map(str::to_string)
}

/// The active repo alone, rooted at its worktree. Other repos of a multi-repo project are not in the
/// worktree, so they are left out of the reviewed view.
pub(crate) fn reviewed_project(
    project: &Project,
    path: &std::path::Path,
) -> Result<Project, ApiError> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .ok_or_else(|| ApiError::internal("configured project has no active repo"))?;
    Ok(Project {
        workspace_root: path.to_string_lossy().into_owned(),
        repos: vec![fluid_core::Repo {
            path: Some(".".into()),
            ..repo.clone()
        }],
        ..project.clone()
    })
}
