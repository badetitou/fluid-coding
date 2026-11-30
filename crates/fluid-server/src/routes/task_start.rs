//! `POST /api/tasks/{key}/start` (ADR-0029): the start flow shared by the Start work button and a
//! card dropped on the Doing column (#98). `?team=<id>` picks the agent team that runs it (ADR-0050);
//! without it the project's first team runs, and `?team=` (empty) keeps the single Fluid Agent.

use std::path::Path as FsPath;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use fluid_core::{AgentRequest, TaskContext, TeamRun, TrustMode, make_brief};

use super::tasks::{BriefQuery, brief_context};
use crate::{AppState, agents, error::ApiError};

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StartTaskResponse {
    pub(crate) branch: String,
    pub(crate) created: bool,
    pub(crate) reused: bool,
    pub(crate) worktree: String,
    pub(crate) conversation_id: String,
    pub(crate) agent: String,
    /// Id of the team that runs the task; absent for the single Fluid Agent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) team: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct TeamQuery {
    team: Option<String>,
}

/// Starts the selected task in an isolated worktree and runs the Fluid Agent on its brief in the
/// background. Returns once the worktree and the pending conversation exist; the run settles the
/// conversation later. The main checkout and its uncommitted work are never touched.
pub(crate) async fn start_task(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Query(query): Query<BriefQuery>,
    Query(team): Query<TeamQuery>,
) -> Result<Json<StartTaskResponse>, ApiError> {
    let context = brief_context(&query);
    Ok(Json(
        start_run(&state, &key, &context, team.team.as_deref()).await?,
    ))
}

/// Starts a task by key using default brief context and the single Fluid Agent. Used by the
/// autowork queue, which does not choose teams yet (#9).
pub(crate) async fn start_task_by_key(
    state: AppState,
    key: &str,
) -> Result<StartTaskResponse, ApiError> {
    start_run(&state, key, &TaskContext::default(), Some("")).await
}

/// The team asked for, read from `.fluid/teams.json` of the project (see `fluid_core::choose_team`).
async fn chosen_team(root: String, requested: Option<&str>) -> Result<Option<TeamRun>, ApiError> {
    if requested.is_some_and(|id| id.trim().is_empty()) {
        return Ok(None);
    }
    let mut teams =
        tokio::task::spawn_blocking(move || fluid_index::load_teams(FsPath::new(&root)))
            .await
            .map_err(|error| ApiError::internal(format!("teams read stopped: {error}")))??;
    teams.normalize();
    teams
        .validate(&super::teams::provider_ids())
        .map_err(|error| ApiError::unprocessable(format!("the teams file is invalid: {error}")))?;
    fluid_core::choose_team(&teams, requested)
        .map_err(|error| ApiError::bad_request(error.to_string()))
}

/// The start flow itself, shared with a drop on the Doing column.
pub(crate) async fn start_run(
    state: &AppState,
    key: &str,
    context: &TaskContext,
    team: Option<&str>,
) -> Result<StartTaskResponse, ApiError> {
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
    // The team is resolved before anything is created, so an unknown team leaves no worktree behind.
    let team = chosen_team(project.workspace_root.clone(), team).await?;
    let task_key = task.key.clone();
    let worktree_branch = branch.clone();
    let worktree_project = project.clone();
    let worktree = tokio::task::spawn_blocking(move || {
        fluid_index::start_task_worktree(&worktree_project, &task_key, &worktree_branch)
    })
    .await
    .map_err(|error| ApiError::internal(format!("worktree task stopped: {error}")))??;

    // Persist before the agent runs, so a crash mid-run never loses the in-progress state.
    super::task_local::mark_started(state, &task, &branch).await?;
    let brief = make_brief(&task, context);
    let conversation_id = agents::new_conversation_id();
    let handoff = fluid_core::handoff_prompt_for(&brief, &task);
    let request = AgentRequest {
        model: None,
        conversation_id: Some(conversation_id.clone()),
        task_key: task.key.clone(),
        prompt: handoff.clone(),
        // The task worktree is the isolation: the agent edits, runs the checks and commits there.
        trust: TrustMode::Auto,
        files: context.files_to_read.clone(),
        brief: serde_json::to_value(&brief).ok(),
    };
    let root = worktree.path.clone();
    let response = |agent: &str, team: Option<String>| StartTaskResponse {
        branch: worktree.branch.clone(),
        created: worktree.created,
        reused: worktree.reused,
        worktree: worktree.path.to_string_lossy().to_string(),
        conversation_id: conversation_id.clone(),
        agent: agent.to_string(),
        team,
    };
    if let Some(team) = team {
        let first = agents::team::member_request(&request, &handoff, &team, 0, None);
        let agent = team
            .members
            .first()
            .map(|member| member.provider_id.clone())
            .ok_or_else(|| ApiError::internal("the chosen team has no members"))?;
        // The conversation and its team exist before the run, so the dock can open it at once.
        {
            let store = state.inner.chat_sessions.lock().await;
            store.start_run(&conversation_id, &agent, &first, &crate::time::now_iso())?;
            store.set_team(&conversation_id, &team)?;
        }
        let started = response(&agent, Some(team.team_id.clone()));
        tokio::spawn(agents::run_team(state.clone(), team, first, handoff, root));
        return Ok(started);
    }
    let agent = agents::build(
        agents::FLUID_ID,
        &state.inner.settings_path,
        Some(agents::Workdir::TaskWorktree(worktree.path.clone())),
    )
    .ok_or_else(|| ApiError::internal("Fluid Agent is not registered"))?;
    // The conversation exists before the run, so the dock can open it while the agent works.
    state.inner.chat_sessions.lock().await.start_run(
        &conversation_id,
        agents::FLUID_ID,
        &request,
        &crate::time::now_iso(),
    )?;
    let started = response(agents::FLUID_ID, None);
    tokio::spawn(agents::settle_background_run(
        state.clone(),
        agent,
        request,
        Some(root),
    ));
    Ok(started)
}

#[cfg(test)]
#[path = "task_start_tests.rs"]
mod tests;
