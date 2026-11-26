//! Persistence glue for local tasks (ADR-0032). In a configured project the issue files under
//! `.claude/issues/` are the source of truth and the in-memory `TaskStore` is a cache reloaded from
//! them after every write. Without a project (demo fixtures) tasks stay in memory only.

use axum::{Json, extract::State};
use fluid_core::{Project, Task, TaskDraft, TaskPatch, TaskSource, TaskStore, TaskWarning};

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

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, fluid_index::TaskWriteError> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ApiError::internal(format!("task write stopped: {error}")))?
        .map_err(ApiError::from)
}

/// Replaces the local snapshot with what is on disk, then rebuilds the in-memory child links.
async fn reload(project: &Project, tasks: &mut TaskStore) -> Result<(), ApiError> {
    let project = project.clone();
    let (local, _warnings) =
        tokio::task::spawn_blocking(move || fluid_index::load_local_tasks(&project))
            .await
            .map_err(|error| ApiError::internal(format!("task reload stopped: {error}")))?;
    tasks.replace_source(TaskSource::Local, local);
    let links = tasks
        .values()
        .filter(|task| task.source == TaskSource::Local)
        .filter_map(|task| task.parent.clone().map(|parent| (parent, task.key.clone())))
        .collect::<Vec<_>>();
    for (parent, child) in links {
        if let Some(parent) = tasks.get_mut(&parent) {
            parent.children.push(child);
        }
    }
    Ok(())
}

/// Creates a local task. Caller holds the store's write lock so numbering and cache stay consistent.
pub(super) async fn create_local(
    state: &AppState,
    tasks: &mut TaskStore,
    draft: TaskDraft,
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
    let created = blocking(move || fluid_index::create_local_task(&written_project, build)).await?;
    reload(&project, tasks).await?;
    Ok(tasks.get(&created.key).cloned().unwrap_or(created))
}

/// Applies a patch to a local task and persists it before the cache changes.
pub(super) async fn patch_local(
    state: &AppState,
    tasks: &mut TaskStore,
    key: &str,
    patch: &TaskPatch,
) -> Result<Task, ApiError> {
    let mut task = tasks
        .get(key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    if task.source != TaskSource::Local {
        return Err(ApiError::bad_request(
            "connected forge issues are read-only",
        ));
    }
    task.apply(patch, &now_iso());
    let Some(project) = persistent_project(state).await else {
        tasks.upsert(task.clone());
        return Ok(task);
    };
    let written_project = project.clone();
    let to_save = task.clone();
    blocking(move || fluid_index::save_local_task(&written_project, &to_save)).await?;
    reload(&project, tasks).await?;
    Ok(tasks.get(key).cloned().unwrap_or(task))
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
