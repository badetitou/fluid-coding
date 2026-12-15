//! Computed view of general settings and the machine config path.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::forge_view::ForgeProviderView;
use super::model::{
    CaptureLevels, ChangesViewMode, DEFAULT_EFFECTIVE_COMMAND, DetectionSource,
    GENERAL_SETTINGS_FILE, GeneralSettings, ModelCatalog, PROVIDERS, RailPosition, find_executable,
    selected_command, selected_provider, upgrade_saved_command,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmProviderView {
    pub id: String,
    pub label: String,
    pub command: String,
    pub detected: bool,
    pub path: Option<String>,
    pub source: DetectionSource,
    /// Models discovered on the user's machine; empty when the runtime is unavailable.
    pub models: Vec<String>,
    /// Whether `models` are installed on the machine, rather than the backend's known aliases.
    pub models_installed: bool,
    /// Whether the chat can pick a model for this provider; the adapter applies it over ACP.
    pub takes_model: bool,
    /// How to install the ACP adapter, when the provider needs one.
    pub install_hint: Option<String>,
    /// The model chosen in the chat for this provider; `None` means the provider's default.
    pub model: Option<String>,
}

/// One agent the registry can run, offered by the default-agent picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentChoice {
    pub id: String,
    pub label: String,
    /// The provider whose command and model choice a built-in ACP agent uses; `None` for others.
    pub provider: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettingsView {
    pub version: u32,
    pub providers: Vec<LlmProviderView>,
    /// Bound agents of the plugin registry. `view` leaves it empty; the route fills it.
    pub agents: Vec<AgentChoice>,
    /// The agent that runs when none is named; `None` until the user picks one.
    pub default_agent: Option<String>,
    /// The provider behind the default agent when it is a built-in ACP agent.
    pub selected: Option<String>,
    pub effective_command: String,
    pub theme: String,
    pub rail_position: RailPosition,
    pub session_tracing: bool,
    /// Opt-in content levels; empty means no content is recorded.
    pub capture_content: CaptureLevels,
    pub confirm_branch_delete: bool,
    pub cleanup_closed_issue_branches: bool,
    pub changes_view_mode: ChangesViewMode,
    /// The forge plugin choice per provider. `view` leaves it empty; the route fills it from the
    /// registry.
    pub forge_plugins: Vec<ForgeProviderView>,
}

pub fn view(
    settings: &GeneralSettings,
    path_env: Option<&OsStr>,
    catalog: &ModelCatalog,
) -> GeneralSettingsView {
    let providers = PROVIDERS
        .iter()
        .map(|definition| {
            let (command, source) = match settings.commands.get(definition.id) {
                Some(command) => (
                    upgrade_saved_command(definition.id, command),
                    DetectionSource::Override,
                ),
                None => (
                    definition.default_command.to_string(),
                    DetectionSource::Default,
                ),
            };
            let program = command.split_whitespace().next().unwrap_or_default();
            let path = find_executable(path_env, program);
            LlmProviderView {
                id: definition.id.to_string(),
                label: definition.label.to_string(),
                detected: path.is_some(),
                path: path.map(|path| path.to_string_lossy().into_owned()),
                command,
                source,
                models: catalog.get(definition.id).cloned().unwrap_or_default(),
                models_installed: definition.models_installed,
                takes_model: definition.takes_model,
                install_hint: definition.install_hint.map(str::to_string),
                model: settings.model_choices.get(definition.id).cloned(),
            }
        })
        .collect();
    let effective_command = selected_command(settings)
        .map(|(_, command)| command)
        .unwrap_or_else(|| DEFAULT_EFFECTIVE_COMMAND.to_string());
    GeneralSettingsView {
        version: 1,
        providers,
        agents: Vec::new(),
        default_agent: settings.default_agent.clone(),
        selected: selected_provider(settings).map(str::to_string),
        effective_command,
        theme: settings.theme.clone(),
        rail_position: settings.rail_position,
        session_tracing: settings.session_tracing,
        capture_content: settings.capture_content.clone(),
        confirm_branch_delete: settings.confirm_branch_delete,
        cleanup_closed_issue_branches: settings.cleanup_closed_issue_branches,
        changes_view_mode: settings.changes_view_mode,
        forge_plugins: Vec::new(),
    }
}

pub fn settings_path_in(home: &Path) -> PathBuf {
    home.join(".fluid-coding").join(GENERAL_SETTINGS_FILE)
}

/// Machine-level settings live with the other user state (`~/.fluid-coding/projects.json` and
/// `~/.fluid-coding/forge`), never under a checkout or the process working directory. A macOS app
/// launched from Finder starts in `/`, which is read-only on a sealed system volume.
pub fn home_from_environment() -> PathBuf {
    resolve_home(
        std::env::var_os("FLUID_CODING_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
        std::env::var_os("FLUID_WORKSPACE").as_deref(),
    )
}

/// Pure resolution, so the ordering can be tested without mutating process-wide environment.
pub(super) fn resolve_home(
    coding_home: Option<&OsStr>,
    home: Option<&OsStr>,
    workspace: Option<&OsStr>,
) -> PathBuf {
    coding_home
        .map(PathBuf::from)
        .or_else(|| home.map(PathBuf::from))
        .or_else(|| workspace.map(|path| PathBuf::from(path).join(".fluid-home")))
        .unwrap_or_else(|| PathBuf::from("./.fluid-home"))
}

pub fn general_settings_path() -> PathBuf {
    settings_path_in(&home_from_environment())
}
