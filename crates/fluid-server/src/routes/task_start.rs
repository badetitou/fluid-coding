//! `POST /api/tasks/{key}/start` (ADR-0029): the start flow shared by the Start work button and a
//! card dropped on the Doing column (#98).

use axum::{
    Json,
    extract::{Path, Query, State},
};
use fluid_core::{
    AgentRequest, Task, TaskBrief, TaskContext, TrustMode, handoff_prompt_for, make_brief,
};

use super::tasks::{BriefQuery, brief_context};
use crate::{AppState, agents, error::ApiError};

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StartTaskResponse {
    pub(crate) branch: String,
    pub(crate) created: bool,
    pub(crate) reused: bool,
    pub(crate) worktree: String,
    pub(crate) conversation_id: String,
    pub(crate) agent: String,
}

/// Starts the selected task in an isolated worktree and runs the default agent on its brief in the
/// background. Returns once the worktree and the pending conversation exist; the run settles the
/// conversation later. The main checkout and its uncommitted work are never touched.
pub(crate) async fn start_task(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Query(query): Query<BriefQuery>,
) -> Result<Json<StartTaskResponse>, ApiError> {
    let context = brief_context(&query);
    match super::task_orchestrate::start_or_orchestrate(&state, &key, &context).await? {
        super::task_orchestrate::StartOutcome::Started(started)
        | super::task_orchestrate::StartOutcome::Child { started, .. } => Ok(Json(started)),
        super::task_orchestrate::StartOutcome::Idle { reason, .. } => {
            Err(ApiError::conflict(reason.message()))
        }
    }
}

/// Starts a task by key using default brief context. Used by the autowork queue.
pub(crate) async fn start_task_by_key(
    state: AppState,
    key: &str,
) -> Result<StartTaskResponse, ApiError> {
    use super::task_orchestrate::{StartOutcome, start_or_orchestrate};
    match start_or_orchestrate(&state, key, &TaskContext::default()).await? {
        StartOutcome::Started(started) | StartOutcome::Child { started, .. } => Ok(started),
        StartOutcome::Idle { reason, .. } => Err(ApiError::conflict(reason.message())),
    }
}

/// The start flow itself, shared with a drop on the Doing column.
pub(crate) async fn start_run(
    state: &AppState,
    key: &str,
    context: &TaskContext,
) -> Result<StartTaskResponse, ApiError> {
    start_run_with(state, key, context, handoff_prompt_for).await
}

/// The start flow with the run's prompt chosen by the caller: the handoff for a start, or a fix
/// instruction for a merge conflict. The worktree, the conversation and the background run are the same.
pub(crate) async fn start_run_with(
    state: &AppState,
    key: &str,
    context: &TaskContext,
    build_prompt: fn(&TaskBrief, &Task) -> String,
) -> Result<StartTaskResponse, ApiError> {
    // A pharo project whose PLexus command cannot start refuses too, before any worktree (ADR-0057).
    let tools = agents::tool_servers::for_active_project(state).await?;
    // So does a missing or unusable default agent.
    agents::check_default(state).await?;
    let workspace = state.workspace().await;
    let task = workspace
        .tasks
        .read()
        .await
        .get(key)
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
    // A pharo project has no checkout to branch from: its code lives in a live image. Refuse before
    // any worktree or task state is created; the PLexus image run is a separate slice of #139.
    if project.kind.is_pharo() {
        return Err(ApiError::unprocessable(
            "Start work for a Pharo project needs a live Pharo image, which is not available yet; \
             no worktree was created",
        ));
    }
    let task_key = task.key.clone();
    let worktree_branch = branch.clone();
    let worktree_project = project.clone();
    let base_branch = context.base_branch.clone();
    let repository = state.repository().await?;
    let worktree = tokio::task::spawn_blocking(move || {
        repository.start_task_worktree(
            &worktree_project,
            &task_key,
            &worktree_branch,
            base_branch.as_deref(),
        )
    })
    .await
    .map_err(|error| ApiError::internal(format!("worktree task stopped: {error}")))??;

    // Persist before the agent runs, so a crash mid-run never loses the in-progress state.
    super::task_local::mark_started(state, &task, &branch).await?;
    let brief = make_brief(&task, context);
    let conversation_id = agents::new_conversation_id();
    let request = AgentRequest {
        model: None,
        attachments: Vec::new(),
        conversation_id: Some(conversation_id.clone()),
        task_key: task.key.clone(),
        prompt: build_prompt(&brief, &task),
        // The task worktree is the isolation: the agent edits, runs the checks and commits there.
        trust: TrustMode::Auto,
        files: context.files_to_read.clone(),
        brief: serde_json::to_value(&brief).ok(),
    };
    let context = agents::RunContext {
        must_be_gated: false,
        cwd: Some(agents::Workdir::TaskWorktree(worktree.path.clone())),
        tools,
        telemetry_key: &conversation_id,
        model: None,
    };
    let agent = agents::for_run(state, None, context).await?;
    let agent_id = agent.manifest().id;
    // The conversation exists before the run, so the dock can open it while the agent works.
    state.inner.chat_sessions.lock().await.start_run(
        &conversation_id,
        &agent_id,
        &request,
        &crate::time::now_iso(),
    )?;
    let root = worktree.path.clone();
    tokio::spawn(agents::settle_background_run(
        state.clone(),
        agent,
        request,
        Some(root),
    ));

    Ok(StartTaskResponse {
        branch: worktree.branch,
        created: worktree.created,
        reused: worktree.reused,
        worktree: worktree.path.to_string_lossy().to_string(),
        conversation_id,
        agent: agent_id,
    })
}

#[cfg(test)]
#[path = "task_start_tests.rs"]
mod tests;
