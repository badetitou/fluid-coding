//! Runs one delegated member as a child ACP session of the lead's team run (ADR-0055).

use std::sync::Arc;

use fluid_core::{
    AgentEvent, AgentProgress, AgentRequest, DelegationError, ToolStatus, member_task_prompt,
    validate_delegation,
};

use super::{nested::NestedProgress, providers, registry::TeamRun};
use crate::{
    AppState,
    agents::{acp, record_run_span, run_span},
    settings,
    telemetry::{RunTelemetry, endpoint_port},
};

/// Why a delegation did not produce an answer. The bridge turns it into a typed MCP error for the lead;
/// the lead's run goes on.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DelegateError {
    Invalid(DelegationError),
    /// The user stopped the run: no new member starts.
    Stopped,
    /// The member's provider cannot start (no command, bad model).
    Provider(String),
    /// The member's session failed or was cancelled.
    Failed(String),
}

impl DelegateError {
    pub(crate) fn code(&self) -> &'static str {
        match self {
            Self::Invalid(DelegationError::UnknownMember { .. }) => "unknown_member",
            Self::Invalid(DelegationError::EmptyTask { .. }) => "empty_task",
            Self::Invalid(DelegationError::LeadIsMember { .. }) => "lead_is_member",
            Self::Stopped => "run_stopped",
            Self::Provider(_) => "provider_unavailable",
            Self::Failed(_) => "member_failed",
        }
    }

    pub(crate) fn message(&self) -> String {
        match self {
            Self::Invalid(error) => error.to_string(),
            Self::Stopped => "the run was stopped; no member can start".into(),
            Self::Provider(message) | Self::Failed(message) => message.clone(),
        }
    }
}

/// Runs `member` on `task` and returns its final messages joined. One member runs at a time per run:
/// a second call waits at the gate. The member gets the lead's working directory and trust, and no
/// MCP server, so it cannot delegate in turn (depth 1).
pub(crate) async fn delegate(
    state: &AppState,
    run: &Arc<TeamRun>,
    member: &str,
    task: &str,
) -> Result<String, DelegateError> {
    let member = validate_delegation(&run.team, member, task)
        .map_err(DelegateError::Invalid)?
        .clone();
    let _turn = run.gate.lock().await;
    if run.was_stopped() {
        return Err(DelegateError::Stopped);
    }
    let settings = settings::read(&state.inner.settings_path);
    let resolved = providers::resolve(&settings, &member.provider_id, member.model.as_deref())
        .map_err(DelegateError::Provider)?;
    let (parent, synthetic) = match run.claim_parent(&member.id, task).await {
        Some(id) => (id, false),
        None => (run.synthetic_parent(&member.id, task), true),
    };
    let nested = run
        .progress
        .clone()
        .map(|sink| Arc::new(NestedProgress::new(parent.clone(), sink)));
    let key = run.next_child_key();
    run.set_child(Some(key.clone()));
    // A stop that came before the key was set could not reach this member: check again.
    if run.was_stopped() {
        run.set_child(None);
        return Err(DelegateError::Stopped);
    }
    let seed = run
        .conversation_id
        .clone()
        .unwrap_or_else(|| run.task_key.clone());
    let request = AgentRequest {
        conversation_id: run.conversation_id.clone(),
        task_key: run.task_key.clone(),
        prompt: member_task_prompt(&member, task),
        trust: run.trust,
        files: Vec::new(),
        brief: None,
        model: None,
        attachments: Vec::new(),
        team: None,
    };
    let config = acp::AcpConfig {
        plugin_id: member.provider_id.clone(),
        label: resolved.label,
        provider_id: resolved.provider,
        command: resolved.command,
        model: resolved.model,
        cwd: run.workdir.clone(),
        telemetry: RunTelemetry::new(&settings, endpoint_port(), &seed),
        run_key: Some(key),
        team_lead: None,
        tool_servers: Vec::new(),
    };
    let started = run_span::now_ms();
    let progress = nested
        .clone()
        .map(|nested| nested as Arc<dyn AgentProgress>);
    let outcome = acp::run(request, config, progress)
        .await
        .map_err(|error| error.to_string());
    run.set_child(None);
    if let Some(conversation) = &run.conversation_id {
        let provider = run_span::provider_name(
            &member.provider_id,
            outcome
                .as_ref()
                .ok()
                .map(|response| response.agent.as_str()),
            settings.selected.as_deref(),
        );
        let record = run_span::RunRecord {
            conversation,
            provider: &provider,
            start_ms: started,
            end_ms: run_span::now_ms(),
            usage: nested.as_ref().and_then(|nested| nested.usage()),
            error: outcome.as_ref().err().map(String::as_str),
            member: Some(&member.id),
        };
        record_run_span(state, &record).await;
    }
    if synthetic && let Some(sink) = &run.progress {
        sink.emit(AgentEvent::ToolFinished {
            id: parent,
            status: if outcome.is_ok() {
                ToolStatus::Done
            } else {
                ToolStatus::Failed
            },
            output: None,
        });
    }
    outcome
        .map(|response| response.messages.join("\n\n"))
        .map_err(DelegateError::Failed)
}
