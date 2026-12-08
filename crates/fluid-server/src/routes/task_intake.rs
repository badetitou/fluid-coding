//! Task intake: a chat with the default agent that turns an idea into an issue draft.
//!
//! The agent only proposes. Nothing is created here; the web client posts the accepted draft to
//! `POST /api/tasks`, which keeps forge routing and validation in one place (ADR-0035).

use std::{path::PathBuf, sync::Arc};

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{AgentPort, AgentQuestion, AgentRequest, AttachmentRef, TrustMode};
use serde::{Deserialize, Serialize};

use crate::{AppState, agents, error::ApiError};

const MAX_MESSAGES: usize = 40;
/// The task key every intake conversation carries; a follow-up is only accepted on one of these.
pub(crate) const INTAKE_TASK_KEY: &str = "task-intake";
const MAX_MESSAGE_BYTES: usize = 8_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum IntakeRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IntakeMessage {
    pub role: IntakeRole,
    pub content: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct IntakeRequest {
    pub messages: Vec<IntakeMessage>,
    /// The conversation a follow-up continues; absent on the first message.
    #[serde(default)]
    pub conversation_id: Option<String>,
    /// The set the user is looking at, so the agent can edit it on this round (#99).
    #[serde(default)]
    pub current_set: Vec<IntakeSetItem>,
    /// Files attached to the latest user message (resolved by `/agents/attachments`).
    #[serde(default)]
    pub attachments: Vec<AttachmentRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IntakeDraft {
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub subtasks: Vec<String>,
}

/// The agent's answer for this round. `draft` and `set` are the complete proposal: an absent one
/// withdraws what the user saw before. A set holds several linked issues (#99). `questions` is a
/// contract-based question card for intake, independent of any provider tool event (#111).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IntakeReply {
    pub reply: String,
    pub draft: Option<IntakeDraft>,
    #[serde(default)]
    pub set: Option<Vec<IntakeSetItem>>,
    #[serde(default)]
    pub questions: Option<Vec<AgentQuestion>>,
}

/// The run starts in the background: the client gets this at once, then follows the pending turn.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct IntakeStart {
    pub(crate) conversation_id: String,
    pub(crate) agent: String,
}

pub(crate) async fn intake(
    State(state): State<AppState>,
    Json(mut request): Json<IntakeRequest>,
) -> Result<Json<IntakeStart>, ApiError> {
    validate_messages(&request.messages).map_err(ApiError::bad_request)?;
    normalize_set(&mut request.current_set).map_err(ApiError::bad_request)?;
    let tools = agents::tool_servers::for_active_project(&state).await?;
    let context = agents::RunContext {
        must_be_gated: false,
        cwd: active_workspace(&state).await.map(agents::Workdir::Project),
        tools,
        telemetry_key: request
            .conversation_id
            .as_deref()
            .unwrap_or(INTAKE_TASK_KEY),
        model: None,
    };
    let agent = agents::for_run(&state, None, context).await?;
    let prompt = build_prompt(&request.messages, &request.current_set);
    // validate_messages guarantees the last message is the user's, so its words are what the user typed.
    let words = request
        .messages
        .last()
        .map(|message| message.content.clone())
        .unwrap_or_default();
    let mut agent_request = AgentRequest {
        model: None,
        attachments: request.attachments,
        conversation_id: request.conversation_id,
        task_key: INTAKE_TASK_KEY.into(),
        prompt,
        trust: TrustMode::Task,
        files: Vec::new(),
        brief: None,
    };
    super::agents::prepare_attachments(&mut agent_request)?;
    start_intake(&state, agent, agent_request, &words)
        .await
        .map(Json)
}

/// Registers the durable conversation before spawning the run, so a client can poll it immediately.
/// `words` is the user's last message: it names a new conversation and is the turn's shown prompt.
/// The request's prompt carries the transcript and instructions for the agent, never shown as a message.
/// `root` stays `None`: an intake run never moves a task to review.
pub(crate) async fn start_intake(
    state: &AppState,
    agent: Arc<dyn AgentPort>,
    mut request: AgentRequest,
    words: &str,
) -> Result<IntakeStart, ApiError> {
    let agent_id = agent.manifest().id;
    let conversation_id = match request.conversation_id.take() {
        Some(id) => {
            check_follow_up(state, &id).await?;
            id
        }
        None => agents::new_conversation_id(),
    };
    request.conversation_id = Some(conversation_id.clone());
    state
        .inner
        .chat_sessions
        .lock()
        .await
        .start_run_with_title(
            &conversation_id,
            &agent_id,
            &request,
            words,
            &crate::time::now_iso(),
            Some(words),
        )?;
    let started = IntakeStart {
        conversation_id: conversation_id.clone(),
        agent: agent_id,
    };
    tokio::spawn(agents::settle_background_run(
        state.clone(),
        agent,
        request,
        None,
    ));
    Ok(started)
}

/// A follow-up may only extend an intake conversation whose previous run has settled: anything else
/// would mix another conversation's turns into this one, or add a turn while one is still running.
async fn check_follow_up(state: &AppState, id: &str) -> Result<(), ApiError> {
    let session = state.inner.chat_sessions.lock().await.get(id)?;
    if session.task_key != INTAKE_TASK_KEY {
        return Err(ApiError::bad_request("not an intake conversation"));
    }
    if session.turns.last().is_some_and(|turn| turn.pending) {
        return Err(ApiError::bad_request("the intake run is still in progress"));
    }
    Ok(())
}

/// Reads the final answer of a settled intake run. Parsing stays on the server, where the existing
/// `parse_reply` owns the `{reply, draft}` contract; the web client only validates the result.
pub(crate) async fn result(
    State(state): State<AppState>,
    Path(conversation_id): Path<String>,
) -> Result<Json<IntakeReply>, ApiError> {
    let session = state
        .inner
        .chat_sessions
        .lock()
        .await
        .get(&conversation_id)?;
    if session.task_key != INTAKE_TASK_KEY {
        return Err(ApiError::bad_request("not an intake conversation"));
    }
    let turn = session
        .turns
        .last()
        .ok_or_else(|| ApiError::internal("the intake run has no turn"))?;
    if turn.pending {
        return Err(ApiError::bad_request("the intake run is still in progress"));
    }
    if let Some(error) = turn
        .messages
        .first()
        .and_then(|message| message.strip_prefix("The run failed: "))
    {
        return Err(ApiError::bad_gateway(format!(
            "the intake agent failed: {error}"
        )));
    }
    parse_reply(&turn.messages.join("\n"))
        .map(Json)
        .map_err(ApiError::bad_gateway)
}

async fn active_workspace(state: &AppState) -> Option<PathBuf> {
    let registry = state.inner.projects.read().await;
    if !registry.is_configured() {
        return None;
    }
    registry
        .active()
        .map(|project| PathBuf::from(&project.workspace_root))
}

pub(crate) fn validate_messages(messages: &[IntakeMessage]) -> Result<(), String> {
    if messages.is_empty() {
        return Err("the intake needs at least one message".into());
    }
    if messages.len() > MAX_MESSAGES {
        return Err(format!(
            "the intake accepts at most {MAX_MESSAGES} messages"
        ));
    }
    if messages.last().map(|message| message.role) != Some(IntakeRole::User) {
        return Err("the last intake message must come from the user".into());
    }
    for message in messages {
        if message.content.trim().is_empty() {
            return Err("intake messages cannot be blank".into());
        }
        if message.content.len() > MAX_MESSAGE_BYTES {
            return Err(format!(
                "an intake message is over {MAX_MESSAGE_BYTES} bytes"
            ));
        }
    }
    Ok(())
}

pub(crate) use super::task_intake_reply::{build_prompt, parse_reply};
pub(crate) use super::task_intake_set::{IntakeSetItem, normalize_set};

#[cfg(test)]
#[path = "task_intake_follow_up_tests.rs"]
mod follow_up_tests;
#[cfg(test)]
#[path = "task_intake_run_tests.rs"]
mod run_tests;
#[cfg(test)]
#[path = "task_intake_set_tests.rs"]
mod set_tests;
#[cfg(test)]
#[path = "task_intake_tests.rs"]
mod tests;
