//! The in-app Fluid Agent: an `AgentPort` that follows the provider selected in General settings.
//! It owns no private tool loop and writes no files; it delegates to the configured CLI adapter.

use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::Arc,
};

use fluid_core::{
    AgentPort, AgentProgress, AgentRequest, AgentResponse, CURRENT_CONTRACT_VERSION, PluginError,
    PluginHost, PluginKind, PluginManifest, PluginPermission, PluginRuntime,
};

use crate::{
    settings::{self, provider_label, selected_command},
    telemetry::{RunTelemetry, endpoint_port},
};

use super::FLUID_ID;
use super::cli::{self, CliConfig, Workdir};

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
}

impl FluidAgent {
    pub(crate) fn new(settings_path: &Path, cwd: Option<Workdir>) -> Self {
        Self {
            settings_path: settings_path.to_path_buf(),
            cwd,
        }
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
        Box::pin(async move {
            let settings = settings::read(&settings_path);
            let (provider_id, command) = selected_command(&settings)
                .ok_or_else(|| PluginError::new(FLUID_ID, NO_PROVIDER))?;
            // A model chosen in the chat applies to this run only; the saved command is unchanged.
            let command = match request.model.as_deref() {
                Some(model) => settings::command_for_model(&provider_id, model)
                    .map_err(|error| PluginError::new(FLUID_ID, error))?,
                None => command,
            };
            let config = CliConfig {
                plugin_id: FLUID_ID.into(),
                label: provider_label(&provider_id)
                    .unwrap_or(&provider_id)
                    .to_string(),
                provider_id,
                command,
                cwd,
                telemetry: RunTelemetry::new(
                    &settings,
                    endpoint_port(),
                    request
                        .conversation_id
                        .as_deref()
                        .unwrap_or(&request.task_key),
                ),
            };
            cli::run(request.clone(), config, progress).await
        })
    }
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

    #[tokio::test]
    async fn refuses_a_run_model_that_the_provider_cannot_take() {
        let root = path("model");
        std::fs::create_dir_all(&root).expect("dir");
        let file = root.join("general-settings.json");
        let mut settings = settings::read(&file);
        apply_patch(
            &mut settings,
            &GeneralSettingsPatch {
                selected: Some(Some("claude".into())),
                ..Default::default()
            },
        )
        .expect("patch");
        write(&file, &settings).expect("write");
        let agent = FluidAgent::new(&file, Some(Workdir::Project(root.clone())));

        let mut shell = request();
        shell.model = Some("opus; rm -rf /".into());
        let error = agent
            .run(&shell)
            .await
            .expect_err("unsafe model is refused");
        assert!(error.to_string().contains("invalid model name"), "{error}");

        let mut codex = request();
        codex.model = Some("sonnet".into());
        settings.selected = Some("codex".into());
        write(&file, &settings).expect("write");
        let error = agent.run(&codex).await.expect_err("codex takes no model");
        assert!(
            error.to_string().contains("does not take a model"),
            "{error}"
        );
        let _ = std::fs::remove_dir_all(root);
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
                commands: BTreeMap::from([("claude".into(), "echo".into())]),
                clear_commands: Vec::new(),
                ..Default::default()
            },
        )
        .expect("patch");
        write(&file, &settings).expect("write");
        let agent = FluidAgent::new(&file, Some(Workdir::Project(root.clone())));
        let response = agent.run(&request()).await.expect("echo runs");
        assert_eq!(response.agent, "claude");
        assert_eq!(response.patches.len(), 0);
        let _ = std::fs::remove_dir_all(root);
    }
}
