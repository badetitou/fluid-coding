//! Task intake: a chat with the Fluid Agent that turns an idea into an issue draft.
//!
//! The agent only proposes. Nothing is created here; the web client posts the accepted draft to
//! `POST /api/tasks`, which keeps forge routing and validation in one place (ADR-0035).

use std::path::PathBuf;

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{AgentPort, AgentRequest, TrustMode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{AppState, agents, error::ApiError};

const MAX_MESSAGES: usize = 40;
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
pub(crate) struct IntakeRequest {
    pub messages: Vec<IntakeMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IntakeDraft {
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub subtasks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IntakeReply {
    pub reply: String,
    pub draft: Option<IntakeDraft>,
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
    Json(request): Json<IntakeRequest>,
) -> Result<Json<IntakeStart>, ApiError> {
    validate_messages(&request.messages).map_err(ApiError::bad_request)?;
    let agent = agents::build(
        agents::FLUID_ID,
        &state.inner.settings_path,
        active_workspace(&state).await.map(agents::Workdir::Project),
    )
    .ok_or_else(|| ApiError::internal("the Fluid Agent is not available"))?;
    let prompt = build_prompt(&request.messages);
    let title = request
        .messages
        .last()
        .map(|message| message.content.clone());
    let agent_request = AgentRequest {
        model: None,
        conversation_id: None,
        task_key: "task-intake".into(),
        prompt,
        trust: TrustMode::Propose,
        files: Vec::new(),
        brief: None,
    };
    start_intake(&state, agent, agent_request, title)
        .await
        .map(Json)
}

/// Registers the durable conversation before spawning the run, so a client can poll it immediately.
/// `root` stays `None`: an intake run never moves a task to review.
pub(crate) async fn start_intake(
    state: &AppState,
    agent: Box<dyn AgentPort>,
    mut request: AgentRequest,
    title: Option<String>,
) -> Result<IntakeStart, ApiError> {
    let conversation_id = agents::new_conversation_id();
    request.conversation_id = Some(conversation_id.clone());
    state
        .inner
        .chat_sessions
        .lock()
        .await
        .start_run_with_title(
            &conversation_id,
            agents::FLUID_ID,
            &request,
            &crate::time::now_iso(),
            title.as_deref(),
        )?;
    let started = IntakeStart {
        conversation_id: conversation_id.clone(),
        agent: agents::FLUID_ID.to_string(),
    };
    tokio::spawn(agents::settle_background_run(
        state.clone(),
        agent,
        request,
        None,
    ));
    Ok(started)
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
    if session.task_key != "task-intake" {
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

/// Asks for one JSON object, so the reply can be parsed without trusting prose.
pub(crate) fn build_prompt(messages: &[IntakeMessage]) -> String {
    build_prompt_with(
        "You help the user turn an idea into an issue for this repository. \
         Ask at most two short questions per turn about the goal, scope and acceptance criteria. \
         Once the outcome is clear, propose a draft.\n\
         Reply with ONLY one JSON object, with no text around it, in this shape:\n\
         {\"reply\": \"<what you say to the user>\", \"draft\": null | {\"title\": \"<one-line outcome>\", \
         \"body\": \"<markdown with Context, Acceptance criteria as - [ ] items, and Out of scope>\", \
         \"subtasks\": [\"<small step>\"]}}\n\
         Set \"draft\" to null while you still need answers.\n\nConversation so far:\n",
        messages,
    )
}

/// Appends the transcript to `intro`; shared by the intake and the Teams assistant.
pub(crate) fn build_prompt_with(intro: &str, messages: &[IntakeMessage]) -> String {
    let mut prompt = String::from(intro);
    for message in messages {
        let speaker = match message.role {
            IntakeRole::User => "User",
            IntakeRole::Assistant => "Assistant",
        };
        prompt.push_str(speaker);
        prompt.push_str(": ");
        prompt.push_str(message.content.trim());
        prompt.push('\n');
    }
    prompt.push_str("\nWrite your next reply now.");
    prompt
}

/// Reads the first JSON object in the agent output and checks the fields the web client relies on.
/// Output with no usable JSON object is shown as a plain reply with no draft.
pub(crate) fn parse_reply(text: &str) -> Result<IntakeReply, String> {
    let plain = text.trim();
    if plain.is_empty() {
        return Err("the agent reply is empty".into());
    }
    let parsed = read_object(text).and_then(|value| reply_from_value(&value));
    let Some(mut reply) = parsed else {
        return Ok(IntakeReply {
            reply: plain.to_string(),
            draft: None,
        });
    };
    reply.reply = reply.reply.trim().to_string();
    if reply.reply.is_empty() {
        return Err("the agent reply has an empty reply".into());
    }
    if let Some(draft) = reply.draft.as_mut() {
        draft.title = draft.title.trim().to_string();
        if draft.title.is_empty() {
            return Err("the agent draft has a blank title".into());
        }
        draft.subtasks = draft
            .subtasks
            .iter()
            .map(|subtask| subtask.trim().to_string())
            .collect();
        if draft.subtasks.iter().any(String::is_empty) {
            return Err("the agent draft has a blank sub-task".into());
        }
    }
    Ok(reply)
}

/// The first JSON object in `text`, from its first `{` to its last `}`.
fn read_object(text: &str) -> Option<Value> {
    let start = text.find('{')?;
    let end = text.rfind('}').filter(|end| *end >= start)?;
    serde_json::from_str::<Value>(&text[start..=end]).ok()
}

/// Reads the intake reply from a JSON object. The model sometimes answers in the agent contract
/// (`agent`, `session`, `patches`, `messages`) instead of the bare reply, so the reply is looked for
/// inside `messages`, either as an object or as a JSON string. Each level is shorter than the one
/// before, so the recursion ends.
fn reply_from_value(value: &Value) -> Option<IntakeReply> {
    if let Ok(reply) = serde_json::from_value::<IntakeReply>(value.clone()) {
        return Some(reply);
    }
    value
        .get("messages")?
        .as_array()?
        .iter()
        .find_map(|message| match message {
            Value::Object(_) => reply_from_value(message),
            Value::String(inner) => read_object(inner).and_then(|object| reply_from_value(&object)),
            _ => None,
        })
}

#[cfg(test)]
#[path = "task_intake_run_tests.rs"]
mod run_tests;
#[cfg(test)]
#[path = "task_intake_tests.rs"]
mod tests;
