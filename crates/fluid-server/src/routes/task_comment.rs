//! `POST /api/tasks/{key}/comment` (step 5.1): a reviewer's comment on an in-review local task runs
//! the default agent again in the task's existing worktree, and the task goes back to In Progress. When
//! the run settles with an answer the task returns to In Review (see `agents::settle_background_run`).

use axum::{
    Json,
    extract::{Path, Query, State},
};
use fluid_core::{
    AgentRequest, TaskSource, TaskStatus, TrustMode, make_brief, review_comment_prompt,
};
use serde::Deserialize;

use super::task_start::StartTaskResponse;
use super::tasks::{BriefQuery, brief_context};
use crate::{AppState, agents, error::ApiError};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CommentRequest {
    comment: String,
}

pub(crate) async fn comment_task(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Query(query): Query<BriefQuery>,
    Json(body): Json<CommentRequest>,
) -> Result<Json<StartTaskResponse>, ApiError> {
    let comment = body.comment.trim().to_string();
    if comment.is_empty() {
        return Err(ApiError::bad_request("comment cannot be blank"));
    }
    // A tool server that cannot start refuses before any worktree or status change (ADR-0057).
    let tools = agents::tool_servers::for_active_project(&state).await?;
    agents::check_default(&state).await?;
    let workspace = state.workspace().await;
    let task = workspace
        .tasks
        .read()
        .await
        .get(&key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    if task.source != TaskSource::Local {
        return Err(ApiError::bad_request(
            "review comments are only supported on local tasks for now",
        ));
    }
    if task.status != TaskStatus::InReview {
        return Err(ApiError::bad_request(
            "only a task in review takes a comment; send the task to review first",
        ));
    }
    let branch = task
        .branch
        .clone()
        .ok_or_else(|| ApiError::bad_request("the task has no branch to continue"))?;
    let project = {
        let registry = state.inner.projects.read().await;
        if !registry.is_configured() {
            return Err(ApiError::bad_request(
                "no configured project to send the comment to",
            ));
        }
        registry
            .active()
            .ok_or_else(|| ApiError::internal("configured project has no active entry"))?
    };
    // The worktree already exists after the first run, so this reuses it and keeps the agent's files.
    let worktree_project = project.clone();
    let worktree_key = task.key.clone();
    let worktree_branch = branch.clone();
    let repository = state.repository().await?;
    let worktree = tokio::task::spawn_blocking(move || {
        repository.start_task_worktree(&worktree_project, &worktree_key, &worktree_branch, None)
    })
    .await
    .map_err(|error| ApiError::internal(format!("worktree task stopped: {error}")))??;

    // Persist the move back to In Progress before the agent runs, as the first start does.
    super::task_local::mark_started(&state, &task, &branch).await?;
    let context = brief_context(&query);
    let brief = make_brief(&task, &context);
    let conversation_id = agents::new_conversation_id();
    let request = AgentRequest {
        model: None,
        attachments: Vec::new(),
        conversation_id: Some(conversation_id.clone()),
        task_key: task.key.clone(),
        prompt: review_comment_prompt(&brief, &task, &comment),
        // Same isolation as the first run: the agent edits and commits only in the task worktree.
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
    let agent = agents::for_run(&state, None, context).await?;
    let agent_id = agent.manifest().id;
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

    Ok(Json(StartTaskResponse {
        branch: worktree.branch,
        created: worktree.created,
        reused: worktree.reused,
        worktree: worktree.path.to_string_lossy().to_string(),
        conversation_id,
        agent: agent_id,
    }))
}

#[cfg(test)]
#[path = "task_comment_tests.rs"]
mod tests;
