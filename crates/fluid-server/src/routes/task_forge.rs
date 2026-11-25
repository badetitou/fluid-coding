//! Refreshes read-only forge issue snapshots for the task board.

use crate::{AppState, error::ApiError};
use fluid_core::TaskSource;

pub(super) async fn refresh(
    state: &AppState,
    requested: Option<TaskSource>,
) -> Result<(), ApiError> {
    let Some(project) = state.inner.projects.read().await.active() else {
        return Ok(());
    };
    let Some(remote) = fluid_index::origin_url(&project) else {
        return Ok(());
    };
    let configured = |name: &str| {
        project
            .settings
            .task_providers
            .iter()
            .any(|item| item == name)
    };
    let (source, slug, kind) = if matches!(requested, None | Some(TaskSource::Github))
        && configured("github")
        && let Some(slug) = fluid_core::github_slug(&remote)
    {
        (TaskSource::Github, slug, fluid_core::ForgeKind::GitHub)
    } else if matches!(requested, None | Some(TaskSource::Gitlab))
        && configured("gitlab")
        && let Some(slug) = fluid_core::gitlab_slug(&remote)
    {
        (TaskSource::Gitlab, slug, fluid_core::ForgeKind::GitLab)
    } else {
        return Ok(());
    };
    if !state.forge().has_account(kind).await {
        state.inner.tasks.write().await.replace_source(source, []);
        return Ok(());
    }
    let issues = match source {
        TaskSource::Github => state.forge().github_issues(&slug).await,
        TaskSource::Gitlab => state.forge().gitlab_issues(&slug).await,
        TaskSource::Local => unreachable!("only remote providers reach this branch"),
    }
    .map_err(|error| ApiError::internal(error.to_string()))?;
    let mapped = issues
        .iter()
        .filter_map(|issue| match source {
            TaskSource::Github => fluid_core::github_issue_task(&slug, issue),
            TaskSource::Gitlab => fluid_core::gitlab_issue_task(&slug, issue),
            TaskSource::Local => None,
        })
        .collect::<Vec<_>>();
    state
        .inner
        .tasks
        .write()
        .await
        .replace_source(source, mapped);
    Ok(())
}
