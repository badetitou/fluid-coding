//! The lead of a team run: the Fluid Agent starts the team's lead instead of the selected provider,
//! with the roster in its prompt and fluid's MCP server declared in `session/new` (ADR-0055).

use std::{path::Path, sync::Arc};

use fluid_core::{
    AgentProgress, AgentRequest, AgentResponse, PluginError, Team, lead_member, lead_prompt_section,
};

use super::{
    LeadLink, providers,
    registry::{CLAIM_WAIT, NewTeamRun, register},
};
use crate::{
    agents::{FLUID_ID, access::Workdir, acp, tool_servers::McpServerSpec},
    settings,
    telemetry::{RunTelemetry, endpoint_port},
};

pub(crate) async fn run_lead(
    settings_path: &Path,
    cwd: Option<Workdir>,
    team: Team,
    tool_servers: Vec<McpServerSpec>,
    request: &AgentRequest,
    progress: Option<Arc<dyn AgentProgress>>,
) -> Result<AgentResponse, PluginError> {
    let fail = |message: String| PluginError::new(FLUID_ID, message);
    let lead = lead_member(&team)
        .ok_or_else(|| fail(format!("team `{}` has no member to lead it", team.id)))?
        .clone();
    let settings = settings::read(settings_path);
    // The lead's model wins; the chat's choice applies when the team names none.
    let model = lead.model.as_deref().or(request.model.as_deref());
    let resolved = providers::resolve(&settings, &lead.provider_id, model).map_err(&fail)?;
    let section = lead_prompt_section(&team);
    let guard = register(NewTeamRun {
        team,
        workdir: cwd.clone(),
        trust: request.trust,
        conversation_id: request.conversation_id.clone(),
        task_key: request.task_key.clone(),
        progress: progress.clone(),
        server_url: format!("http://127.0.0.1:{}", endpoint_port()),
        claim_wait: CLAIM_WAIT,
    })
    .map_err(&fail)?;
    let mut led = request.clone();
    led.prompt = format!("{section}\nRequest:\n{}", request.prompt);
    led.team = None;
    let config = acp::AcpConfig {
        plugin_id: FLUID_ID.into(),
        label: resolved.label,
        provider_id: resolved.provider,
        command: resolved.command,
        model: resolved.model,
        cwd,
        telemetry: RunTelemetry::new(
            &settings,
            endpoint_port(),
            request
                .conversation_id
                .as_deref()
                .unwrap_or(&request.task_key),
        ),
        run_key: None,
        team_lead: Some(LeadLink(Arc::clone(&guard.0))),
        tool_servers,
    };
    let result = acp::run(led, config, progress).await;
    // The entry goes when the run settles, however it ended.
    drop(guard);
    result
}
