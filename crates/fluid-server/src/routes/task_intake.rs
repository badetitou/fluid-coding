//! Task intake: a chat with the Fluid Agent that turns an idea into an issue draft.
//!
//! The agent only proposes. Nothing is created here; the web client posts the accepted draft to
//! `POST /api/tasks`, which keeps forge routing and validation in one place (ADR-0035).

use std::path::PathBuf;

use axum::{Json, extract::State};
use fluid_core::{AgentRequest, TrustMode};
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

pub(crate) async fn intake(
    State(state): State<AppState>,
    Json(request): Json<IntakeRequest>,
) -> Result<Json<IntakeReply>, ApiError> {
    validate_messages(&request.messages).map_err(ApiError::bad_request)?;
    let agent = agents::build(
        agents::FLUID_ID,
        &state.inner.settings_path,
        active_workspace(&state).await.map(agents::Workdir::Project),
    )
    .ok_or_else(|| ApiError::internal("the Fluid Agent is not available"))?;
    let agent_request = AgentRequest {
        conversation_id: None,
        task_key: "task-intake".into(),
        prompt: build_prompt(&request.messages),
        trust: TrustMode::Propose,
        files: Vec::new(),
        brief: None,
    };
    let response = agent
        .run(&agent_request)
        .await
        .map_err(ApiError::bad_request)?;
    parse_reply(&response.messages.join("\n"))
        .map(Json)
        .map_err(ApiError::bad_request)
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
mod tests {
    use super::*;

    fn user(content: &str) -> IntakeMessage {
        IntakeMessage {
            role: IntakeRole::User,
            content: content.into(),
        }
    }

    fn assistant(content: &str) -> IntakeMessage {
        IntakeMessage {
            role: IntakeRole::Assistant,
            content: content.into(),
        }
    }

    #[test]
    fn accepts_a_question_turn_without_a_draft() {
        let reply = parse_reply(r#"{"reply": "Which screen is affected?", "draft": null}"#)
            .expect("question");
        assert_eq!(reply.reply, "Which screen is affected?");
        assert!(reply.draft.is_none());
    }

    #[test]
    fn reads_a_draft_wrapped_in_prose() {
        let text = "Here it is:\n{\"reply\": \"Draft ready.\", \"draft\": {\"title\": \" Export CSV \", \
                    \"body\": \"## Context\", \"subtasks\": [\"Add button\", \" Test export \"]}}\nThanks";
        let reply = parse_reply(text).expect("draft");
        let draft = reply.draft.expect("draft present");
        assert_eq!(draft.title, "Export CSV");
        assert_eq!(draft.subtasks, vec!["Add button", "Test export"]);
    }

    #[test]
    fn shows_output_without_a_json_object_as_a_plain_reply() {
        let reply = parse_reply("  I cannot help with that.\n").expect("plain");
        assert_eq!(reply.reply, "I cannot help with that.");
        assert!(reply.draft.is_none());
        assert_eq!(
            parse_reply("} before {").expect("plain").reply,
            "} before {"
        );
        assert_eq!(
            parse_reply("Try {this} one").expect("plain").reply,
            "Try {this} one"
        );
        assert!(parse_reply("  \n").is_err());
    }

    #[test]
    fn reads_a_fenced_json_reply() {
        let text =
            "```json\n{\"reply\": \"Draft ready.\", \"draft\": {\"title\": \"Export\"}}\n```";
        let reply = parse_reply(text).expect("fenced");
        assert_eq!(reply.draft.expect("draft").title, "Export");
    }

    #[test]
    fn reads_the_reply_inside_an_agent_contract_envelope() {
        // Shape seen in the task chat: the model wrapped its reply in the agent contract, with the
        // reply object itself as a message. The question must reach the user, not the raw JSON.
        let text = r#"{"agent":"task-intake","session":null,"patches":[],"messages":[{"reply":"Which scope?","draft":null}],"narrative":"Read STATUS.md"}"#;
        let reply = parse_reply(text).expect("envelope");
        assert_eq!(reply.reply, "Which scope?");
        assert!(reply.draft.is_none());
    }

    #[test]
    fn reads_a_draft_inside_an_envelope_with_string_messages() {
        let text = r#"{"agent":"opencode","session":"s","patches":[],"messages":["{\"reply\": \"Draft ready.\", \"draft\": {\"title\": \"Export CSV\", \"subtasks\": [\"Add button\"]}}"]}"#;
        let draft = parse_reply(text).expect("envelope").draft.expect("draft");
        assert_eq!(draft.title, "Export CSV");
        assert_eq!(draft.subtasks, vec!["Add button"]);
    }

    #[test]
    fn envelope_without_a_reply_stays_a_plain_reply() {
        let text =
            r#"{"agent":"x","session":"s","patches":[],"messages":[{"title":"no reply here"}]}"#;
        let reply = parse_reply(text).expect("plain");
        assert_eq!(reply.reply, text);
        assert!(reply.draft.is_none());
    }

    #[test]
    fn rejects_blank_titles_subtasks_and_replies() {
        assert!(parse_reply(r#"{"reply": "x", "draft": {"title": "  "}}"#).is_err());
        assert!(
            parse_reply(r#"{"reply": "x", "draft": {"title": "ok", "subtasks": [" "]}}"#).is_err()
        );
        assert!(parse_reply(r#"{"reply": " ", "draft": null}"#).is_err());
    }

    #[test]
    fn validates_the_transcript_shape() {
        assert!(validate_messages(&[]).is_err());
        assert!(validate_messages(&[user("idea"), assistant("question")]).is_err());
        assert!(validate_messages(&[user("   ")]).is_err());
        assert!(validate_messages(&[user("idea")]).is_ok());
        let long = vec![user("idea"); MAX_MESSAGES + 1];
        assert!(validate_messages(&long).is_err());
    }

    #[test]
    fn prompt_keeps_the_transcript_in_order() {
        let prompt = build_prompt(&[user("Add export"), assistant("Which format?"), user("CSV")]);
        let first = prompt.find("User: Add export").expect("first");
        let second = prompt.find("Assistant: Which format?").expect("second");
        let third = prompt.find("User: CSV").expect("third");
        assert!(first < second && second < third);
        assert!(prompt.contains("ONLY one JSON object"));
    }
}
