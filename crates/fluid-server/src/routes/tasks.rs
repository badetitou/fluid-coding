use axum::{
    Json,
    extract::{Path, Query, State},
};
use fluid_core::{
    AgentRequest, ForgeKind, Task, TaskBrief, TaskContext, TaskDraft, TaskPatch,
    TaskProviderManifest, TaskQuery, TaskSource, TaskStatus, handoff_prompt, local_key, make_brief,
    provider_manifests, serialize_local_markdown,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{AppState, agents, error::ApiError, time::now_iso};

pub(crate) async fn list_tasks(
    State(state): State<AppState>,
    Query(query): Query<TaskListQuery>,
) -> Result<Json<Vec<Task>>, ApiError> {
    let statuses = query
        .statuses
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .filter_map(TaskStatus::parse)
        .collect();
    let source = match query.source.as_deref() {
        None => None,
        Some(value) => Some(TaskSource::parse(value).ok_or_else(|| {
            ApiError::bad_request("unknown source; expected local, github or gitlab")
        })?),
    };
    let labels = query
        .labels
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|label| !label.is_empty())
        .map(str::to_string)
        .collect();
    let task_query = TaskQuery {
        statuses,
        source,
        labels,
        milestone: query.milestone,
        parent: query.parent,
        search: query.search,
        limit: query.limit.unwrap_or(200),
        offset: query.offset.unwrap_or_default(),
    };
    super::task_forge::refresh(&state, task_query.source).await?;
    Ok(Json(state.inner.tasks.read().await.list(&task_query)))
}

#[derive(Debug, Deserialize)]
pub(crate) struct TaskListQuery {
    statuses: Option<String>,
    source: Option<String>,
    labels: Option<String>,
    milestone: Option<String>,
    parent: Option<String>,
    search: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
}

pub(crate) async fn task_providers() -> Json<Vec<TaskProviderManifest>> {
    Json(provider_manifests())
}

pub(crate) async fn get_task(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<Task>, ApiError> {
    let tasks = state.inner.tasks.read().await;
    tasks
        .get(&key)
        .cloned()
        .map(Json)
        .ok_or_else(|| ApiError::not_found("task not found"))
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StartTaskResponse {
    branch: String,
    created: bool,
    reused: bool,
    worktree: String,
    conversation_id: String,
    agent: String,
    messages: Vec<String>,
}

/// Starts the selected task in an isolated worktree and runs the Fluid Agent on its brief. The main
/// checkout and its uncommitted work are never touched.
pub(crate) async fn start_task(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Query(query): Query<BriefQuery>,
) -> Result<Json<StartTaskResponse>, ApiError> {
    let task = state
        .inner
        .tasks
        .read()
        .await
        .get(&key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    let branch = task
        .branch
        .clone()
        .unwrap_or_else(|| fluid_core::branch_name(&task));
    let project = {
        let registry = state.inner.projects.read().await;
        if !registry.is_configured() {
            return Err(ApiError::bad_request(
                "no configured project to start work in",
            ));
        }
        registry
            .active()
            .ok_or_else(|| ApiError::internal("configured project has no active entry"))?
    };
    let task_key = task.key.clone();
    let worktree_branch = branch.clone();
    let worktree_project = project.clone();
    let worktree = tokio::task::spawn_blocking(move || {
        fluid_index::start_task_worktree(&worktree_project, &task_key, &worktree_branch)
    })
    .await
    .map_err(|error| ApiError::internal(format!("worktree task stopped: {error}")))??;

    let context = brief_context(&query);
    let brief = make_brief(&task, &context);
    let request = AgentRequest {
        conversation_id: Some(agents::new_conversation_id()),
        task_key: task.key.clone(),
        prompt: handoff_prompt(&brief),
        trust: Default::default(),
        files: context.files_to_read.clone(),
        brief: serde_json::to_value(&brief).ok(),
    };
    let agent = agents::build(
        agents::FLUID_ID,
        &state.inner.settings_path,
        Some(worktree.path.clone()),
    )
    .ok_or_else(|| ApiError::internal("Fluid Agent is not registered"))?;
    let mut response = agent.run(&request).await.map_err(ApiError::bad_request)?;
    let provider = response.agent.clone();
    let conversation_id = agents::record_run(
        &state,
        &provider,
        &request,
        &mut response,
        Some(worktree.path.clone()),
    )
    .await?;

    if task.source == TaskSource::Local {
        let mut tasks = state.inner.tasks.write().await;
        if let Some(stored) = tasks.get_mut(&task.key) {
            stored.branch = Some(branch.clone());
            stored.apply(
                &TaskPatch {
                    status: Some(TaskStatus::InProgress),
                    ..Default::default()
                },
                &now_iso(),
            );
        }
    }

    Ok(Json(StartTaskResponse {
        branch: worktree.branch,
        created: worktree.created,
        reused: worktree.reused,
        worktree: worktree.path.to_string_lossy().to_string(),
        conversation_id,
        agent: response.agent,
        messages: response.messages,
    }))
}

pub(crate) async fn create_task(
    State(state): State<AppState>,
    Json(draft): Json<TaskDraft>,
) -> Result<Json<Task>, ApiError> {
    if draft.title.trim().is_empty() {
        return Err(ApiError::bad_request("task title cannot be blank"));
    }
    let requested = draft.source.source();
    let target = super::task_forge::resolve(&state, requested).await?;
    let remote = match requested {
        Some(TaskSource::Local) => None,
        Some(source @ (TaskSource::Github | TaskSource::Gitlab)) => Some(
            target
                .filter(|target| target.source == source && target.connected)
                .ok_or_else(|| {
                    ApiError::bad_request(format!(
                        "{} is not connected for the active repository",
                        source.as_str()
                    ))
                })?,
        ),
        None => target.filter(|target| target.connected),
    };
    if let Some(target) = remote {
        if draft.parent.is_some() {
            return Err(ApiError::bad_request(
                "forge issues cannot be created as sub-tasks yet",
            ));
        }
        if draft.milestone.is_some() {
            return Err(ApiError::bad_request(
                "forge issues cannot be created with a milestone yet",
            ));
        }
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
        let task = match target.kind {
            ForgeKind::GitHub => fluid_core::github_issue_task(&target.slug, &issue),
            ForgeKind::GitLab => fluid_core::gitlab_issue_task(&target.slug, &issue),
        }
        .ok_or_else(|| ApiError::internal("forge returned an issue the board cannot display"))?;
        state.inner.tasks.write().await.upsert(task.clone());
        return Ok(Json(task));
    }
    let mut tasks = state.inner.tasks.write().await;
    if let Some(parent) = &draft.parent {
        if tasks.get(parent).is_none() {
            return Err(ApiError::bad_request(format!(
                "unknown parent task `{parent}`"
            )));
        }
    }
    let number = tasks.next_local_number();
    let key = local_key(number);
    let now = now_iso();
    let mut task = Task::local(number, draft.title, &now);
    task.body = draft.body;
    task.parent = draft.parent;
    task.labels = draft.labels;
    task.milestone = draft.milestone;
    if let Some(parent) = &task.parent {
        if let Some(parent) = tasks.get_mut(parent) {
            parent.children.push(key.clone());
        }
    }
    tasks.upsert(task.clone());
    Ok(Json(task))
}

pub(crate) async fn patch_task(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Json(patch): Json<TaskPatch>,
) -> Result<Json<Task>, ApiError> {
    let mut tasks = state.inner.tasks.write().await;
    let task = tasks
        .get_mut(&key)
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    if task.source != TaskSource::Local {
        return Err(ApiError::bad_request(
            "connected forge issues are read-only",
        ));
    }
    task.apply(&patch, &now_iso());
    Ok(Json(task.clone()))
}

pub(crate) async fn task_brief(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Query(query): Query<BriefQuery>,
) -> Result<Json<TaskBrief>, ApiError> {
    let context = brief_context(&query);
    let tasks = state.inner.tasks.read().await;
    let task = tasks
        .get(&key)
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    Ok(Json(make_brief(task, &context)))
}

#[derive(Debug, Deserialize)]
pub(crate) struct BriefQuery {
    files: Option<String>,
    commands: Option<String>,
    rules: Option<String>,
}

fn brief_context(query: &BriefQuery) -> TaskContext {
    let split = |value: &Option<String>| {
        value
            .as_deref()
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    TaskContext {
        files_to_read: split(&query.files),
        commands: split(&query.commands),
        rules: split(&query.rules),
    }
}

pub(crate) async fn task_local_markdown(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let tasks = state.inner.tasks.read().await;
    let task = tasks
        .get(&key)
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    if task.source != TaskSource::Local {
        return Err(ApiError::bad_request(
            "only local issues have Markdown files",
        ));
    }
    Ok(Json(json!({ "markdown": serialize_local_markdown(task) })))
}

#[cfg(test)]
#[path = "tasks_tests.rs"]
mod tests;
