//! Resolves, refreshes and creates issues through the forge of the active repository.

use crate::{AppState, error::ApiError};
use fluid_core::{ForgeKind, TaskSource};

/// A provider configured for the active repo's `origin`, plus whether an account is connected.
pub(super) struct ForgeTarget {
    pub(super) source: TaskSource,
    pub(super) kind: ForgeKind,
    pub(super) slug: String,
    pub(super) connected: bool,
}

/// Auto resolution prefers GitHub, then GitLab, matching the board's snapshot refresh. An explicit
/// request only ever selects that provider, so callers can report a clear error when it is absent.
pub(super) async fn resolve(
    state: &AppState,
    requested: Option<TaskSource>,
) -> Result<Option<ForgeTarget>, ApiError> {
    let Some(project) = state.inner.projects.read().await.active() else {
        return Ok(None);
    };
    let Some(remote) = fluid_index::origin_url(&project) else {
        return Ok(None);
    };
    // An empty list means "no restriction", like `local_enabled`: the forge matching `origin` is
    // used by default, and only an explicit list narrows it.
    let configured = |name: &str| {
        let providers = &project.settings.task_providers;
        providers.is_empty() || providers.iter().any(|item| item == name)
    };
    let mut target = if matches!(requested, None | Some(TaskSource::Github))
        && configured("github")
        && let Some(slug) = fluid_core::github_slug(&remote)
    {
        Some(ForgeTarget {
            source: TaskSource::Github,
            kind: ForgeKind::GitHub,
            slug,
            connected: false,
        })
    } else if matches!(requested, None | Some(TaskSource::Gitlab))
        && configured("gitlab")
        && let Some(slug) = fluid_core::gitlab_slug(&remote)
    {
        Some(ForgeTarget {
            source: TaskSource::Gitlab,
            kind: ForgeKind::GitLab,
            slug,
            connected: false,
        })
    } else {
        None
    };
    if let Some(target) = &mut target {
        target.connected = state.forge().has_account(target.kind).await;
    }
    Ok(target)
}

/// Refreshes the read-only snapshot shown on the board. An unconnected provider shows no cards.
pub(super) async fn refresh(
    state: &AppState,
    requested: Option<TaskSource>,
) -> Result<(), ApiError> {
    let Some(target) = resolve(state, requested).await? else {
        return Ok(());
    };
    if !target.connected {
        state
            .workspace()
            .await
            .tasks
            .write()
            .await
            .replace_source(target.source, []);
        return Ok(());
    }
    let issues = match target.kind {
        ForgeKind::GitHub => state.forge().github_issues(&target.slug).await,
        ForgeKind::GitLab => state.forge().gitlab_issues(&target.slug).await,
    }
    .map_err(|error| ApiError::internal(error.to_string()))?;
    let mapped = issues
        .iter()
        .filter_map(|issue| match target.kind {
            ForgeKind::GitHub => fluid_core::github_issue_task(&target.slug, issue),
            ForgeKind::GitLab => fluid_core::gitlab_issue_task(&target.slug, issue),
        })
        .collect::<Vec<_>>();
    state
        .workspace()
        .await
        .tasks
        .write()
        .await
        .replace_source(target.source, mapped);
    Ok(())
}
