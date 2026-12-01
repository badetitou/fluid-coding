//! Resolves, refreshes and creates issues through the forge of the active repository.

use crate::{AppState, error::ApiError};
use fluid_core::{ForgeKind, ForgeReviewState, Task, TaskDraft, TaskSource, forge_task_status};
use serde_json::Value;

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

/// Creates one issue on the connected forge and returns it as a board task. A parent must be an
/// issue of the same GitHub repository already on the board; it is attached as a native sub-issue
/// after the issue exists. A failed link is reported with the created key, never hidden.
pub(super) async fn create_remote(
    state: &AppState,
    target: &ForgeTarget,
    draft: &TaskDraft,
) -> Result<Task, ApiError> {
    if draft.milestone.is_some() {
        return Err(ApiError::bad_request(
            "forge issues cannot be created with a milestone yet",
        ));
    }
    let parent = match draft.parent.as_deref() {
        Some(key) => Some(resolve_parent(state, target, key).await?),
        None => None,
    };
    let issue = state
        .forge()
        .create_issue(
            target.kind,
            &target.slug,
            &draft.title,
            &draft.body,
            &draft.labels,
        )
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
    let mut task = match target.kind {
        ForgeKind::GitHub => fluid_core::github_issue_task(&target.slug, &issue),
        ForgeKind::GitLab => fluid_core::gitlab_issue_task(&target.slug, &issue),
    }
    .ok_or_else(|| ApiError::internal("forge returned an issue the board cannot display"))?;
    if let Some((parent_key, parent_number)) = parent {
        let child_id = issue.get("id").and_then(Value::as_u64).unwrap_or_default();
        state
            .forge()
            .link_sub_issue(target.kind, &target.slug, parent_number, child_id)
            .await
            .map_err(|error| {
                ApiError::internal(format!(
                    "created {} but could not attach it to {parent_key}: {error}",
                    task.key
                ))
            })?;
        task.parent = Some(parent_key);
    }
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    tasks.upsert(task.clone());
    tasks.link_children();
    Ok(task)
}

/// Checks that a requested parent can take a native sub-issue: GitHub only, in this repository,
/// and present on the board. Returns the parent key with its issue number.
async fn resolve_parent(
    state: &AppState,
    target: &ForgeTarget,
    key: &str,
) -> Result<(String, u64), ApiError> {
    if target.kind != ForgeKind::GitHub {
        return Err(ApiError::bad_request(
            "gitlab issues cannot be created as sub-issues yet",
        ));
    }
    let number = fluid_core::github_parent_number(&target.slug, key).ok_or_else(|| {
        ApiError::bad_request("the parent must be an issue of the active repository")
    })?;
    let on_board = state
        .workspace()
        .await
        .tasks
        .read()
        .await
        .get(key)
        .is_some();
    if !on_board {
        return Err(ApiError::bad_request(format!(
            "the parent {key} is not on the board"
        )));
    }
    Ok((key.to_string(), number))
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
    let mut mapped = with_delivery(state, &target, mapped).await;
    fluid_core::detach_missing_parents(&mut mapped);
    // The autowork flag is queue state kept in the store, not on the forge: carry it over.
    let queued: std::collections::HashSet<String> = state
        .workspace()
        .await
        .tasks
        .read()
        .await
        .values()
        .filter(|task| task.source == target.source && task.autowork)
        .map(|task| task.key.clone())
        .collect();
    for task in &mut mapped {
        task.autowork = queued.contains(&task.key);
    }
    state
        .workspace()
        .await
        .tasks
        .write()
        .await
        .replace_source(target.source, mapped);
    Ok(())
}

/// Sets each forge task's board status from its delivery: the open request for its branch (draft
/// means in progress, ready means in review) and whether that branch already exists locally. A
/// failed read keeps the issue's own status and is logged.
async fn with_delivery(state: &AppState, target: &ForgeTarget, mut tasks: Vec<Task>) -> Vec<Task> {
    let reviews = match state.forge().open_reviews(target.kind, &target.slug).await {
        Ok(reviews) => reviews,
        Err(error) => {
            tracing::warn!(%error, "forge: cannot read open requests for the board");
            Vec::new()
        }
    };
    let project = state.inner.projects.read().await.active();
    let branches = match project.map(|project| fluid_index::list_local_branches(&project)) {
        Some(Ok(branches)) => branches,
        Some(Err(error)) => {
            tracing::warn!(%error, "forge: cannot list local branches for the board");
            Vec::new()
        }
        None => Vec::new(),
    };
    for task in &mut tasks {
        // The issue is the source of truth, but the local checkout knows whether its work started.
        fluid_core::attach_worktree_branch(task, &branches);
        let branch = task
            .branch
            .clone()
            .unwrap_or_else(|| fluid_core::branch_name(task));
        let open_draft = reviews
            .iter()
            .find(|review| review.state == ForgeReviewState::Open && review.source_branch == branch)
            .map(|review| review.draft);
        task.status = forge_task_status(task.status, branches.contains(&branch), open_draft);
    }
    tasks
}

/// Refreshes the forge snapshot for the autowork queue. Returns the key prefix of the active repo's
/// issues (`github:owner/repo#`), so the queue only ever picks issues of that repository.
pub(crate) async fn refresh_for_queue(state: &AppState) -> Result<Option<String>, ApiError> {
    refresh(state, None).await?;
    Ok(resolve(state, None)
        .await?
        .map(|target| format!("{}:{}#", target.source.as_str(), target.slug)))
}
