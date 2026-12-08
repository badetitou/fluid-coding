//! Resolves a run's agent through the plugin registry (ADR-0064). The registry holds each agent's
//! manifest; a run adds what only it knows: the saved command and model, the cwd, the project's
//! tool servers and the telemetry key. Nothing here matches on agent ids.

use std::{collections::BTreeMap, fmt, path::PathBuf, sync::Arc};

use fluid_core::{AgentPort, PluginRegistry, PluginRuntime};

use super::{
    ConfiguredAgent, Workdir,
    acp::AcpConfig,
    configured::{in_plugin_dir, manifest_command, manifest_provider},
    tool_servers::McpServerSpec,
};
use crate::{
    error::ApiError,
    settings::{
        self,
        model::{
            GeneralSettings, agent_provider, is_valid_model_name, provider_label,
            provider_takes_model, upgrade_saved_command,
        },
    },
    telemetry::{RunTelemetry, endpoint_port},
};

/// What a run adds to its agent's manifest.
pub(crate) struct RunContext<'a> {
    pub(crate) cwd: Option<Workdir>,
    /// The project's MCP servers, declared in `session/new` (ADR-0057).
    pub(crate) tools: Vec<McpServerSpec>,
    /// Names the run in the telemetry receiver: the conversation id, else the task key.
    pub(crate) telemetry_key: &'a str,
    /// A model chosen in the chat applies to this run only; the saved choice is the fallback.
    pub(crate) model: Option<&'a str>,
    /// A review run: the agent must be confined, or the run is refused (see `AcpConfig::must_be_gated`).
    pub(crate) must_be_gated: bool,
}

/// Why no agent could be resolved. Each is a refusal before anything spawns, never a panic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AgentError {
    /// No agent was named and General settings pick no default.
    NoDefault,
    Unknown(String),
    Unbound(String),
    UnknownDefault(String),
    UnboundDefault(String),
    InvalidModel(String),
}

impl AgentError {
    pub(crate) fn code(&self) -> &'static str {
        match self {
            Self::NoDefault => "noDefaultAgent",
            Self::Unknown(_) => "unknownAgent",
            Self::Unbound(_) => "unboundAgent",
            Self::UnknownDefault(_) => "unknownDefaultAgent",
            Self::UnboundDefault(_) => "unboundDefaultAgent",
            Self::InvalidModel(_) => "invalidModel",
        }
    }
}

impl fmt::Display for AgentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDefault => formatter
                .write_str("No default agent. Choose one in Settings → General, then save."),
            Self::Unknown(id) => write!(formatter, "agent plugin `{id}` is not registered"),
            Self::Unbound(id) => write!(formatter, "agent plugin `{id}` cannot run yet"),
            Self::UnknownDefault(id) => write!(
                formatter,
                "The default agent `{id}` is not registered. Choose another in Settings → General."
            ),
            Self::UnboundDefault(id) => write!(
                formatter,
                "The default agent `{id}` cannot run. Choose another in Settings → General."
            ),
            Self::InvalidModel(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for AgentError {}

impl From<AgentError> for ApiError {
    fn from(error: AgentError) -> Self {
        let code = error.code();
        match &error {
            AgentError::Unknown(_) => ApiError::not_found(error.to_string()),
            _ => ApiError::bad_request(&error),
        }
        .with_code(code)
    }
}

/// The agent registered under `id`, configured for one run.
pub(crate) fn resolve(
    registry: &PluginRegistry,
    plugin_dirs: &BTreeMap<String, PathBuf>,
    settings: &GeneralSettings,
    id: &str,
    context: RunContext<'_>,
) -> Result<Arc<dyn AgentPort>, AgentError> {
    if registry.manifest(id).is_none() {
        return Err(AgentError::Unknown(id.to_string()));
    }
    let agent = registry
        .agent(id)
        .ok_or_else(|| AgentError::Unbound(id.to_string()))?;
    let manifest = agent.manifest();
    // An in-process built-in (the `fake` test double) has no command to configure.
    if manifest.runtime != PluginRuntime::Process {
        return if id == super::FAKE_ID {
            Ok(agent)
        } else {
            Err(AgentError::Unbound(id.to_string()))
        };
    }
    let command = manifest_command(&manifest).ok_or_else(|| AgentError::Unbound(id.to_string()))?;
    // Only a built-in agent takes the saved command and model of its provider. An installed
    // agent runs its own manifest command, even if its `config.provider` names a built-in one.
    let (provider_id, command, model) = if agent_provider(id).is_some() {
        let provider_id = manifest_provider(&manifest);
        let command = match settings.commands.get(&provider_id) {
            Some(saved) if !saved.trim().is_empty() => upgrade_saved_command(&provider_id, saved),
            _ => command,
        };
        let model =
            run_model(settings, &provider_id, context.model).map_err(AgentError::InvalidModel)?;
        (provider_id, command, model)
    } else {
        if context.model.is_some() {
            return Err(AgentError::InvalidModel(format!(
                "{} does not take a model",
                manifest.label
            )));
        }
        let command = in_plugin_dir(&command, plugin_dirs.get(id).map(PathBuf::as_path));
        (manifest.id.clone(), command, None)
    };
    let config = AcpConfig {
        plugin_id: manifest.id.clone(),
        provider_id,
        label: manifest.label.clone(),
        command,
        model,
        cwd: context.cwd,
        telemetry: RunTelemetry::new(settings, endpoint_port(), context.telemetry_key),
        run_key: None,
        tool_servers: context.tools,
        must_be_gated: context.must_be_gated,
    };
    Ok(Arc::new(ConfiguredAgent::new(manifest, config)))
}

/// Like `resolve` for the agent named by General settings; errors name it as the default.
pub(crate) fn resolve_default(
    registry: &PluginRegistry,
    plugin_dirs: &BTreeMap<String, PathBuf>,
    settings: &GeneralSettings,
    context: RunContext<'_>,
) -> Result<Arc<dyn AgentPort>, AgentError> {
    let id = settings
        .default_agent
        .as_deref()
        .ok_or(AgentError::NoDefault)?;
    resolve(registry, plugin_dirs, settings, id, context).map_err(|error| match error {
        AgentError::Unknown(id) => AgentError::UnknownDefault(id),
        AgentError::Unbound(id) => AgentError::UnboundDefault(id),
        other => other,
    })
}

/// Resolves from the app's registry and the saved settings: the named agent, else the default.
pub(crate) async fn for_run(
    state: &crate::AppState,
    id: Option<&str>,
    context: RunContext<'_>,
) -> Result<Arc<dyn AgentPort>, AgentError> {
    let settings = settings::read(&state.inner.settings_path);
    let plugins = state.plugins().await;
    let (registry, dirs) = (&plugins.registry, &plugins.plugin_dirs);
    match id {
        Some(id) => resolve(registry, dirs, &settings, id, context),
        None => resolve_default(registry, dirs, &settings, context),
    }
}

/// Refuses early when the default agent could not run, so a start refused for it creates no
/// worktree. The agent itself is resolved again, with its cwd, once the worktree exists.
pub(crate) async fn check_default(state: &crate::AppState) -> Result<(), AgentError> {
    let context = RunContext {
        must_be_gated: false,
        cwd: None,
        tools: Vec::new(),
        telemetry_key: "",
        model: None,
    };
    for_run(state, None, context).await.map(|_| ())
}

/// The model for one run: the chat's choice, else the provider's saved one. A name that could not
/// be a model id, or a provider that takes no model, refuses the run before anything spawns.
fn run_model(
    settings: &GeneralSettings,
    provider_id: &str,
    requested: Option<&str>,
) -> Result<Option<String>, String> {
    let Some(model) =
        requested.or_else(|| settings.model_choices.get(provider_id).map(String::as_str))
    else {
        return Ok(None);
    };
    if !is_valid_model_name(model) {
        return Err(format!("invalid model name: {model}"));
    }
    if !provider_takes_model(provider_id) {
        let label = provider_label(provider_id).unwrap_or(provider_id);
        return Err(format!("{label} does not take a model"));
    }
    Ok(Some(model.to_string()))
}
