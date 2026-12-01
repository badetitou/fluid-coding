//! The in-app Fluid Agent: an `AgentPort` that follows the provider selected in General settings.
//! It owns no private tool loop and writes no files; it delegates to the ACP adapter.

use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::Arc,
};

use fluid_core::{
    AgentPort, AgentProgress, AgentRequest, AgentResponse, CURRENT_CONTRACT_VERSION, PluginError,
    PluginHost, PluginKind, PluginManifest, PluginPermission, PluginRuntime, Team,
};

use crate::{
    settings::{self, provider_label, selected_command},
    telemetry::{RunTelemetry, endpoint_port},
};

use super::FLUID_ID;
use super::access::Workdir;
use super::acp::{self, AcpConfig};
use super::team;
use super::tool_servers::McpServerSpec;

const NO_PROVIDER: &str = "No LLM provider selected. Choose one in Settings → General, then save.";

pub(crate) fn manifest() -> PluginManifest {
    PluginManifest {
        id: FLUID_ID.into(),
        label: "Fluid Agent (selected provider)".into(),
        kind: PluginKind::Agent,
        version: "0.1.0".into(),
        capabilities: vec!["run".into(), "patch".into(), "configured-command".into()],
        config: Some(serde_json::json!({ "source": "generalSettings.selected" })),
        runtime: PluginRuntime::Process,
        host: PluginHost::Server,
        entry: "settings.general.selected".into(),
        permissions: vec![PluginPermission::ProcessSpawn, PluginPermission::NetworkOut],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
    }
}

#[derive(Debug, Clone)]
pub(crate) struct FluidAgent {
    settings_path: PathBuf,
    cwd: Option<Workdir>,
    /// The team to run when the request names one (ADR-0055); resolved by the route.
    team: Option<Team>,
    /// The project's MCP servers, declared in `session/new` (ADR-0057).
    tool_servers: Vec<McpServerSpec>,
}

impl FluidAgent {
    pub(crate) fn new(settings_path: &Path, cwd: Option<Workdir>) -> Self {
        Self {
            settings_path: settings_path.to_path_buf(),
            cwd,
            team: None,
            tool_servers: Vec::new(),
        }
    }

    /// Runs this team's lead instead of the selected provider.
    pub(crate) fn with_team(mut self, team: Option<Team>) -> Self {
        self.team = team;
        self
    }

    /// Declares the project's MCP servers (a pharo project's PLexus server) in every run.
    pub(crate) fn with_tool_servers(mut self, servers: Vec<McpServerSpec>) -> Self {
        self.tool_servers = servers;
        self
    }
}

impl AgentPort for FluidAgent {
    fn manifest(&self) -> PluginManifest {
        manifest()
    }

    fn run<'a>(
        &'a self,
        request: &'a AgentRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        self.start(request, None)
    }

    fn run_with_progress<'a>(
        &'a self,
        request: &'a AgentRequest,
        progress: Arc<dyn AgentProgress>,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        self.start(request, Some(progress))
    }
}

impl FluidAgent {
    /// Resolves the selected provider now, so a missing selection fails before anything spawns.
    fn start<'a>(
        &'a self,
        request: &'a AgentRequest,
        progress: Option<Arc<dyn AgentProgress>>,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        let settings_path = self.settings_path.clone();
        let cwd = self.cwd.clone();
        let team = self.team.clone();
        let tool_servers = self.tool_servers.clone();
        Box::pin(async move {
            if let Some(wanted) = &request.team {
                return match team {
                    Some(team) if team.id == *wanted => {
                        team::run_lead(&settings_path, cwd, team, tool_servers, request, progress)
                            .await
                    }
                    _ => Err(PluginError::new(
                        FLUID_ID,
                        format!("team `{wanted}` was not resolved for this run"),
                    )),
                };
            }
            let settings = settings::read(&settings_path);
            let (provider_id, command) = selected_command(&settings)
                .ok_or_else(|| PluginError::new(FLUID_ID, NO_PROVIDER))?;
            // A model chosen in the chat applies to this run only; the saved choice is the fallback.
            let model = run_model(&settings, &provider_id, request.model.as_deref())
                .map_err(|error| PluginError::new(FLUID_ID, error))?;
            let config = AcpConfig {
                plugin_id: FLUID_ID.into(),
                label: provider_label(&provider_id)
                    .unwrap_or(&provider_id)
                    .to_string(),
                provider_id,
                command,
                model,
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
                team_lead: None,
                tool_servers,
            };
            acp::run(request.clone(), config, progress).await
        })
    }
}

/// The model for one run: the chat's choice, else the provider's saved one. A name that could not
/// be a model id, or a provider that takes no model, refuses the run before anything spawns.
pub(super) fn run_model(
    settings: &settings::model::GeneralSettings,
    provider_id: &str,
    requested: Option<&str>,
) -> Result<Option<String>, String> {
    let Some(model) =
        requested.or_else(|| settings.model_choices.get(provider_id).map(String::as_str))
    else {
        return Ok(None);
    };
    if !settings::model::is_valid_model_name(model) {
        return Err(format!("invalid model name: {model}"));
    }
    if !settings::model::provider_takes_model(provider_id) {
        let label = provider_label(provider_id).unwrap_or(provider_id);
        return Err(format!("{label} does not take a model"));
    }
    Ok(Some(model.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{GeneralSettingsPatch, apply_patch, write};
    use std::collections::BTreeMap;

    fn path(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "fluid-agent-{label}-{nanos}-{pid}",
            pid = std::process::id()
        ))
    }

    fn request() -> AgentRequest {
        AgentRequest {
            model: None,
            attachments: Vec::new(),
            team: None,
            conversation_id: None,
            task_key: "local:12".into(),
            prompt: "Fix the parser".into(),
            trust: fluid_core::TrustMode::Propose,
            files: Vec::new(),
            brief: None,
        }
    }

    #[test]
    fn manifest_declares_a_process_plugin_bound_to_general_settings() {
        let declared = manifest();
        declared.validate().expect("valid manifest");
        assert_eq!(declared.id, FLUID_ID);
        assert_eq!(declared.entry, "settings.general.selected");
        assert_eq!(declared.runtime, PluginRuntime::Process);
        assert!(
            declared
                .permissions
                .contains(&PluginPermission::ProcessSpawn)
        );
    }

    #[tokio::test]
    async fn refuses_to_run_without_an_explicit_selection() {
        let root = path("no-selection");
        std::fs::create_dir_all(&root).expect("dir");
        let agent = FluidAgent::new(&root.join("general-settings.json"), None);
        let error = agent.run(&request()).await.expect_err("no provider");
        assert_eq!(error.plugin, FLUID_ID);
        assert!(error.message.contains("Settings"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_run_model_is_the_chat_choice_else_the_saved_one_and_is_validated() {
        let mut settings = settings::model::GeneralSettings::default();
        assert_eq!(run_model(&settings, "claude", None), Ok(None));
        settings
            .model_choices
            .insert("claude".into(), "opus".into());
        assert_eq!(
            run_model(&settings, "claude", None),
            Ok(Some("opus".into()))
        );
        assert_eq!(
            run_model(&settings, "claude", Some("sonnet")),
            Ok(Some("sonnet".into()))
        );
        let shell = run_model(&settings, "claude", Some("opus; rm -rf /")).expect_err("shell");
        assert!(shell.contains("invalid model name"), "{shell}");
        let none = run_model(&settings, "codex", Some("sonnet")).expect_err("codex takes none");
        assert!(none.contains("does not take a model"), "{none}");
    }

    #[tokio::test]
    async fn uses_the_selected_command_when_it_runs() {
        let root = path("selected");
        std::fs::create_dir_all(&root).expect("dir");
        let file = root.join("general-settings.json");
        let mut settings = settings::read(&file);
        apply_patch(
            &mut settings,
            &GeneralSettingsPatch {
                selected: Some(Some("claude".into())),
                commands: BTreeMap::from([(
                    "claude".into(),
                    crate::agents::scripted_agent_command("full"),
                )]),
                clear_commands: Vec::new(),
                ..Default::default()
            },
        )
        .expect("patch");
        write(&file, &settings).expect("write");
        let agent = FluidAgent::new(&file, Some(Workdir::Project(root.clone())));
        let response = agent
            .run(&request())
            .await
            .expect("the scripted agent runs");
        assert_eq!(response.agent, "claude");
        let _ = std::fs::remove_dir_all(root);
    }
}
