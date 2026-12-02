//! Persistence glue for local tasks (ADR-0032). In a configured project the issue files under
//! `.claude/issues/` are the source of truth and the in-memory `TaskStore` is a cache reloaded from
//! them after every write. Without a project (demo fixtures) tasks stay in memory only.

use axum::{Json, extract::State};
use fluid_core::{
    Project, Task, TaskDraft, TaskPatch, TaskSource, TaskStatus, TaskStore, TaskWarning,
};
use fluid_index::TaskWriteError;

use crate::{AppState, error::ApiError, time::now_iso};

/// The active project when it is a real, configured one; `None` for the demo fallback.
async fn persistent_project(state: &AppState) -> Option<Project> {
    let registry = state.inner.projects.read().await;
    if registry.is_configured() {
        registry.active()
    } else {
        None
    }
}

/// Runs a blocking file operation; the inner result keeps the typed write error.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, TaskWriteError> + Send + 'static,
) -> Result<Result<T, TaskWriteError>, ApiError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ApiError::internal(format!("task write stopped: {error}")))
}

/// Replaces the local snapshot with what is on disk (children are re-linked by the store).
async fn reload(project: &Project, tasks: &mut TaskStore) -> Result<(), ApiError> {
    let project = project.clone();
    let (local, _warnings) =
        tokio::task::spawn_blocking(move || fluid_index::load_local_tasks(&project))
            .await
            .map_err(|error| ApiError::internal(format!("task reload stopped: {error}")))?;
    tasks.replace_source(TaskSource::Local, local);
    Ok(())
}

/// Creates a local task. Caller holds the store's write lock so numbering and cache stay consistent.
pub(super) async fn create_local(
    state: &AppState,
    tasks: &mut TaskStore,
    draft: TaskDraft,
) -> Result<Task, ApiError> {
    create_in(state, tasks, draft, false).await
}

/// Creates the task of an agent chat. Unlike `create_local` it works when local tasks are off: the task
/// is kept in `.fluid/tasks`, so the chat keeps its worktree and request on the board.
pub(super) async fn create_chat(
    state: &AppState,
    tasks: &mut TaskStore,
    draft: TaskDraft,
) -> Result<Task, ApiError> {
    create_in(state, tasks, draft, true).await
}

async fn create_in(
    state: &AppState,
    tasks: &mut TaskStore,
    draft: TaskDraft,
    chat: bool,
) -> Result<Task, ApiError> {
    if let Some(parent) = &draft.parent {
        if tasks.get(parent).is_none() {
            return Err(ApiError::bad_request(format!(
                "unknown parent task `{parent}`"
            )));
        }
    }
    let now = now_iso();
    let build = move |number: u64| {
        let mut task = Task::local(number, draft.title, &now);
        task.body = draft.body;
        task.parent = draft.parent;
        task.labels = draft.labels;
        task.milestone = draft.milestone;
        task
    };
    let Some(project) = persistent_project(state).await else {
        let task = build(tasks.next_local_number());
        if let Some(parent) = task.parent.clone().and_then(|key| tasks.get_mut(&key)) {
            parent.children.push(task.key.clone());
        }
        tasks.upsert(task.clone());
        return Ok(task);
    };
    let written_project = project.clone();
    let created = blocking(move || {
        if chat {
            fluid_index::create_chat_task(&written_project, build)
        } else {
            fluid_index::create_local_task(&written_project, build)
        }
    })
    .await??;
    reload(&project, tasks).await?;
    Ok(tasks.get(&created.key).cloned().unwrap_or(created))
}

/// Applies a patch to a local task. The file on disk is re-read under the store lock and the patch
/// is applied to that, so edits made outside fluid (board.py, an agent) are never overwritten. The
/// cache changes only after the write succeeded; a vanished file reloads the cache and is a 404.
pub(super) async fn patch_local(
    state: &AppState,
    tasks: &mut TaskStore,
    key: &str,
    patch: &TaskPatch,
) -> Result<Task, ApiError> {
    let cached = tasks
        .get(key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    if cached.source != TaskSource::Local {
        return super::task_autowork::patch_forge_autowork(tasks, key, patch);
    }
    let now = now_iso();
    let Some(project) = persistent_project(state).await else {
        let mut task = cached;
        task.apply(patch, &now);
        tasks.upsert(task.clone());
        return Ok(task);
    };
    let number = cached
        .number
        .ok_or_else(|| ApiError::bad_request("local task has no number"))?;
    let written_project = project.clone();
    let patch = patch.clone();
    let written = blocking(move || {
        fluid_index::update_local_task(&written_project, number, |task| task.apply(&patch, &now))
    })
    .await;
    if let Err(error) = written? {
        if matches!(error, TaskWriteError::NotFound(_)) {
            // The file vanished or stopped parsing: show what is really on disk.
            reload(&project, tasks).await?;
        }
        return Err(error.into());
    }
    reload(&project, tasks).await?;
    tasks
        .get(key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found after reload"))
}

/// Moves a local task to in-progress on its branch; forge tasks are left alone.
pub(super) async fn mark_started(
    state: &AppState,
    task: &Task,
    branch: &str,
) -> Result<(), ApiError> {
    if task.source != TaskSource::Local {
        return Ok(());
    }
    let patch = TaskPatch {
        status: Some(TaskStatus::InProgress),
        branch: Some(branch.to_string()),
        ..Default::default()
    };
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    patch_local(state, &mut tasks, &task.key, &patch).await?;
    Ok(())
}

/// Moves a local task to `In Review` once its agent run finished in the task's worktree. A task the
/// user already moved elsewhere during the run keeps the status they chose.
pub(crate) async fn mark_in_review(state: &AppState, key: &str) -> Result<(), ApiError> {
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    let Some(task) = tasks.get(key).cloned() else {
        return Ok(());
    };
    if task.source != TaskSource::Local || task.status != TaskStatus::InProgress {
        return Ok(());
    }
    let patch = TaskPatch {
        status: Some(TaskStatus::InReview),
        ..Default::default()
    };
    patch_local(state, &mut tasks, key, &patch).await?;
    Ok(())
}

/// Records the pull request opened for a local task in its file, so the task keeps linking to it.
pub(super) async fn link_pull_request(
    state: &AppState,
    tasks: &mut TaskStore,
    key: &str,
    url: &str,
) -> Result<(), ApiError> {
    let mut cached = tasks
        .get(key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    let link = |task: &mut Task| {
        if !task.links.pull_requests.iter().any(|known| known == url) {
            task.links.pull_requests.push(url.to_string());
        }
    };
    let Some(project) = persistent_project(state).await else {
        link(&mut cached);
        tasks.upsert(cached);
        return Ok(());
    };
    let number = cached
        .number
        .ok_or_else(|| ApiError::bad_request("local task has no number"))?;
    let owned_url = url.to_string();
    let written_project = project.clone();
    blocking(move || {
        fluid_index::update_local_task(&written_project, number, |task| {
            if !task.links.pull_requests.contains(&owned_url) {
                task.links.pull_requests.push(owned_url);
            }
        })
    })
    .await??;
    reload(&project, tasks).await
}

/// `GET /api/tasks/warnings`: problems found reading local issue files. Always empty in demo mode.
pub(crate) async fn warnings(
    State(state): State<AppState>,
) -> Result<Json<Vec<TaskWarning>>, ApiError> {
    let Some(project) = persistent_project(&state).await else {
        return Ok(Json(Vec::new()));
    };
    let (_, warnings) =
        tokio::task::spawn_blocking(move || fluid_index::load_local_tasks(&project))
            .await
            .map_err(|error| ApiError::internal(format!("task scan stopped: {error}")))?;
    Ok(Json(warnings))
}

#[cfg(test)]
#[path = "task_local_tests.rs"]
mod tests;
