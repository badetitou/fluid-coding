//! Computed view of general settings and the machine config path.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::model::{
    ChangesViewMode, DEFAULT_EFFECTIVE_COMMAND, DetectionSource, GENERAL_SETTINGS_FILE,
    GeneralSettings, ModelCatalog, PROVIDERS, RailPosition, find_executable, proposed_model,
    provider_label, selected_command_with_models, upgrade_saved_command,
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
    /// Command template with a `{model}` placeholder, when the provider supports model selection.
    pub model_command: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettingsView {
    pub version: u32,
    pub providers: Vec<LlmProviderView>,
    pub selected: Option<String>,
    pub effective_command: String,
    pub theme: String,
    pub rail_position: RailPosition,
    pub session_tracing: bool,
    pub capture_gen_ai_content: bool,
    pub confirm_branch_delete: bool,
    pub changes_view_mode: ChangesViewMode,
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
                None => {
                    let proposed = proposed_model(definition, catalog)
                        .zip(definition.model_command)
                        .map(|(model, template)| template.replace("{model}", model))
                        .unwrap_or_else(|| definition.default_command.to_string());
                    (proposed, DetectionSource::Default)
                }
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
                model_command: definition.model_command.map(str::to_string),
            }
        })
        .collect();
    let effective_command = selected_command_with_models(settings, catalog)
        .map(|(_, command)| command)
        .or_else(|| {
            let label = provider_label(settings.selected.as_deref()?)?;
            Some(format!("{label}: no installed model"))
        })
        .unwrap_or_else(|| DEFAULT_EFFECTIVE_COMMAND.to_string());
    GeneralSettingsView {
        version: 1,
        providers,
        selected: settings.selected.clone(),
        effective_command,
        theme: settings.theme.clone(),
        rail_position: settings.rail_position,
        session_tracing: settings.session_tracing,
        capture_gen_ai_content: settings.capture_gen_ai_content,
        confirm_branch_delete: settings.confirm_branch_delete,
        changes_view_mode: settings.changes_view_mode,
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
