//! `POST /api/teams/assistant`: a chat turn that helps design the teams document.
//!
//! The agent only proposes. Nothing is written here; the client accepts a proposal through
//! `PUT /api/teams`, which validates again. Proposals are checked with the same Rust validation, and
//! unknown providers are rejected with a typed error, never dropped.

use axum::{Json, extract::State};
use fluid_core::{AgentPort, AgentRequest, TeamsDocument, TrustMode};
use serde::{Deserialize, Serialize};

use super::task_intake::{IntakeMessage, build_prompt_with, validate_messages};
use super::teams::{provider_ids, workspace_root};
use crate::{AppState, agents, agents::fake::SCRIPTED_TASK, error::ApiError};

#[derive(Debug, Deserialize)]
pub(crate) struct AssistRequest {
    pub messages: Vec<IntakeMessage>,
    #[serde(default)]
    pub teams: TeamsDocument,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct AssistReply {
    pub reply: String,
    pub proposal: Option<TeamsDocument>,
}

#[derive(Deserialize)]
struct RawReply {
    reply: String,
    #[serde(default)]
    proposal: Option<TeamsDocument>,
}

pub(super) async fn assist(
    State(state): State<AppState>,
    Json(request): Json<AssistRequest>,
) -> Result<Json<AssistReply>, ApiError> {
    let root = workspace_root(&state).await?;
    let agent = agents::build(
        agents::FLUID_ID,
        &state.inner.settings_path,
        Some(agents::Workdir::Project(root)),
    )
    .ok_or_else(|| ApiError::internal("the Fluid Agent is not available"))?;
    run(agent.as_ref(), request).await.map(Json)
}

/// One assistant turn against any `AgentPort`; the route passes the Fluid Agent, tests the fake.
pub(super) async fn run(
    agent: &dyn AgentPort,
    request: AssistRequest,
) -> Result<AssistReply, ApiError> {
    validate_messages(&request.messages).map_err(ApiError::bad_request)?;
    let known = provider_ids();
    let agent_request = AgentRequest {
        model: None,
        attachments: Vec::new(),
        team: None,
        conversation_id: None,
        task_key: SCRIPTED_TASK.into(),
        prompt: prompt(&request, &known),
        trust: TrustMode::Propose,
        files: Vec::new(),
        brief: None,
    };
    let response = agent.run(&agent_request).await.map_err(|error| {
        tracing::warn!(%error, "teams assistant agent failed");
        ApiError::bad_gateway(format!("the agent could not answer: {error}"))
    })?;
    parse(&response.messages.join("\n"), &known)
}

fn prompt(request: &AssistRequest, known: &[String]) -> String {
    let current = serde_json::to_string(&request.teams).unwrap_or_else(|_| "{\"teams\":[]}".into());
    let intro = format!(
        "You help the user design agent teams for this project. Ask at most two short questions per \
         turn about the goal, roles and workflow. Once clear, propose the complete teams document.\n\
         Each member has id, role, providerId (one of: {}), optional model and instructions.\n\
         Reply with ONLY one JSON object: {{\"reply\": \"<what you say>\", \"proposal\": null | \
         {{\"teams\": [{{\"id\": \"\", \"name\": \"\", \"members\": [{{\"id\": \"\", \"role\": \"\", \
         \"providerId\": \"\"}}]}}]}}}}\n\
         Set \"proposal\" to null while you still need answers. A proposal replaces the whole document.\n\
         Current teams: {current}\n\nConversation so far:\n",
        known.join(", ")
    );
    build_prompt_with(&intro, &request.messages)
}

fn parse(text: &str, known: &[String]) -> Result<AssistReply, ApiError> {
    let plain = text.trim();
    if plain.is_empty() {
        return Err(ApiError::bad_gateway("the agent reply is empty"));
    }
    let raw = plain.find('{').and_then(|start| {
        let end = plain.rfind('}').filter(|end| *end >= start)?;
        serde_json::from_str::<RawReply>(&plain[start..=end]).ok()
    });
    let Some(raw) = raw else {
        return Ok(AssistReply {
            reply: plain.to_string(),
            proposal: None,
        });
    };
    let proposal = match raw.proposal {
        Some(mut teams) => {
            teams.normalize();
            teams.validate(known).map_err(|error| {
                tracing::warn!(%error, "teams assistant proposal rejected");
                ApiError::unprocessable(format!(
                    "the proposed teams are invalid: {error}; known providers: {}",
                    known.join(", ")
                ))
            })?;
            Some(teams)
        }
        None => None,
    };
    Ok(AssistReply {
        reply: raw.reply.trim().to_string(),
        proposal,
    })
}
