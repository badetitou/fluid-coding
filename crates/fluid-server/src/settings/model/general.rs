//! General settings document, patch semantics, validation and typed errors.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::capture::{CaptureLevels, from_legacy};
use super::error::{SettingsError, validate_command};
use super::forge_plugins::{apply_forge_choices, sanitize_forge_plugins, validate_forge_choices};
use super::providers::{
    DEFAULT_THEME, LegacyAgent, TEST_DOUBLE_AGENT, is_known_provider, is_known_theme,
    is_pre_acp_command, is_removed_provider, is_valid_agent_id, is_valid_model_name,
    legacy_provider_agent, pre_acp_model, provider_takes_model,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DetectionSource {
    Override,
    Default,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RailPosition {
    #[default]
    Left,
    Right,
}

/// How the Changes view groups files. Machine-level and independent of any repository.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangesViewMode {
    #[default]
    List,
    Tree,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettings {
    pub version: u32,
    /// The agent plugin that task start, intake and comment runs use when none is named
    /// (ADR-0064).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_agent: Option<String>,
    /// The provider id files written before the Agent port stored under `selected`. Read-only:
    /// `sanitize` turns it into `default_agent` unless that is set, and it is never written back.
    #[serde(default, rename = "selected", skip_serializing)]
    pub legacy_selected: Option<String>,
    #[serde(default)]
    pub commands: BTreeMap<String, String>,
    /// The model chosen in the chat for each provider that takes one. Over ACP the adapter applies
    /// it; it is never part of the command. An absent entry means the provider's own default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub model_choices: BTreeMap<String, String>,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub rail_position: RailPosition,
    /// Instrument local agent runs with the loopback OTLP receiver. Metadata only by default.
    #[serde(default = "default_true")]
    pub session_tracing: bool,
    /// Opt-in content levels kept in captured spans (ADR-0085). Empty by default: no content.
    #[serde(default)]
    pub capture_content: CaptureLevels,
    /// The boolean files written before capture levels stored. Read-only: `sanitize` maps it to
    /// `capture_content` unless that is set, and it is never written back.
    #[serde(default, rename = "captureGenAiContent", skip_serializing)]
    pub legacy_capture_content: Option<bool>,
    /// Ask before deleting a branch and its worktree from the branch selector. On by default.
    #[serde(default = "default_true")]
    pub confirm_branch_delete: bool,
    /// Remove an issue's worktree and merged local branch when its forge issue is closed (#391).
    /// On by default; an unmerged branch or a dirty worktree is always kept.
    #[serde(default = "default_true")]
    pub cleanup_closed_issue_branches: bool,
    /// Flat file list or the tree shaped by `fluid-core`. The list stays the default.
    #[serde(default)]
    pub changes_view_mode: ChangesViewMode,
    /// The forge plugin chosen per provider slug (`github`, `gitlab`). An absent provider uses
    /// its built-in plugin (ADR-0064).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub forge_plugins: BTreeMap<String, String>,
}

/// The agent a legacy `selected` value means. A provider id maps to its built-in agent; a provider
/// that has no agent (Copilot, DeepSeek Harness, removed Ollama) reads as no default.
fn migrate_selected(selected: String) -> Option<String> {
    match legacy_provider_agent(&selected) {
        LegacyAgent::Agent(agent) => Some(agent.to_string()),
        LegacyAgent::NoAgent => None,
        LegacyAgent::NotAProvider => Some(selected),
    }
}

fn default_theme() -> String {
    DEFAULT_THEME.to_string()
}

fn default_true() -> bool {
    true
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            version: 1,
            default_agent: None,
            legacy_selected: None,
            commands: BTreeMap::new(),
            model_choices: BTreeMap::new(),
            theme: default_theme(),
            rail_position: RailPosition::default(),
            session_tracing: true,
            capture_content: CaptureLevels::new(),
            legacy_capture_content: None,
            confirm_branch_delete: true,
            cleanup_closed_issue_branches: true,
            changes_view_mode: ChangesViewMode::List,
            forge_plugins: BTreeMap::new(),
        }
    }
}

/// Rejects anything that cannot be represented by version 1, including unknown ids.
pub fn sanitize(value: GeneralSettings) -> Option<GeneralSettings> {
    if value.version != 1 {
        return None;
    }
    let mut settings = GeneralSettings::default();
    for (id, command) in value.commands {
        // ADR-0054 migration: Ollama is gone, and an old one-shot command falls back to the
        // provider's ACP default.
        if is_removed_provider(&id) {
            continue;
        }
        if !is_known_provider(&id) {
            return None;
        }
        let command = validate_command(&command).ok()?;
        if is_pre_acp_command(&id, &command) {
            if let Some(model) = pre_acp_model(&id, &command) {
                settings.model_choices.insert(id, model);
            }
        } else {
            settings.commands.insert(id, command);
        }
    }
    for (id, model) in value.model_choices {
        if provider_takes_model(&id) && is_valid_model_name(&model) {
            settings.model_choices.insert(id, model);
        }
    }
    // Whether the agent exists is the registry's question, answered when a run starts.
    // An explicit `defaultAgent` always wins over the legacy `selected` of the same file.
    let migrated = value.legacy_selected.and_then(migrate_selected);
    if let Some(id) = value.default_agent.or(migrated) {
        if !is_valid_agent_id(&id) {
            return None;
        }
        settings.default_agent = Some(id);
    }
    if !is_known_theme(&value.theme) {
        return None;
    }
    settings.theme = value.theme;
    settings.rail_position = value.rail_position;
    settings.session_tracing = value.session_tracing;
    // An explicit set wins over the legacy boolean of the same file.
    settings.capture_content = match (
        value.capture_content.is_empty(),
        value.legacy_capture_content,
    ) {
        (true, Some(legacy)) => from_legacy(legacy),
        _ => value.capture_content,
    };
    settings.confirm_branch_delete = value.confirm_branch_delete;
    settings.cleanup_closed_issue_branches = value.cleanup_closed_issue_branches;
    settings.changes_view_mode = value.changes_view_mode;
    // Whether the plugin is installed is the registry's question, answered at use.
    settings.forge_plugins = sanitize_forge_plugins(value.forge_plugins);
    Some(settings)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettingsPatch {
    /// `null` clears the default agent; an absent field leaves it untouched.
    #[serde(
        default,
        deserialize_with = "deserialize_selected",
        skip_serializing_if = "Option::is_none"
    )]
    pub default_agent: Option<Option<String>>,
    #[serde(default)]
    pub commands: BTreeMap<String, String>,
    /// Providers whose command override is dropped, so their own proposal applies again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clear_commands: Vec<String>,
    /// Chosen model per provider; `null` clears the choice back to the provider's default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub model_choices: BTreeMap<String, Option<String>>,
    /// An absent field leaves the stored theme untouched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// An absent field leaves the stored navigation position untouched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail_position: Option<RailPosition>,
    /// An absent field leaves session tracing at its current value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_tracing: Option<bool>,
    /// An absent field leaves the capture levels untouched; a set replaces them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture_content: Option<CaptureLevels>,
    /// An absent field leaves the branch-delete confirmation at its current value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm_branch_delete: Option<bool>,
    pub cleanup_closed_issue_branches: Option<bool>,
    /// An absent field leaves the Changes view mode untouched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes_view_mode: Option<ChangesViewMode>,
    /// Forge plugin per provider slug; `null` returns the provider to its built-in plugin.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub forge_plugins: BTreeMap<String, Option<String>>,
}

fn deserialize_selected<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::Null => Ok(Some(None)),
        serde_json::Value::String(id) => Ok(Some(Some(id))),
        other => Err(serde::de::Error::custom(format!(
            "invalid selection: {other}"
        ))),
    }
}

/// Validates the whole patch before mutating anything.
pub fn apply_patch(
    settings: &mut GeneralSettings,
    patch: &GeneralSettingsPatch,
) -> Result<(), SettingsError> {
    for (id, command) in &patch.commands {
        if !is_known_provider(id) {
            return Err(SettingsError::UnknownProvider(id.clone()));
        }
        validate_command(command)?;
    }
    for id in &patch.clear_commands {
        if !is_known_provider(id) {
            return Err(SettingsError::UnknownProvider(id.clone()));
        }
    }
    for (id, model) in &patch.model_choices {
        if !is_known_provider(id) {
            return Err(SettingsError::UnknownProvider(id.clone()));
        }
        if let Some(model) = model {
            if !provider_takes_model(id) || !is_valid_model_name(model) {
                return Err(SettingsError::InvalidModel(model.clone()));
            }
        }
    }
    if let Some(Some(id)) = &patch.default_agent {
        // The scripted test double is never a user's default.
        if !is_valid_agent_id(id) || id == TEST_DOUBLE_AGENT {
            return Err(SettingsError::InvalidAgent(id.clone()));
        }
    }
    if let Some(id) = &patch.theme {
        if !is_known_theme(id) {
            return Err(SettingsError::UnknownTheme(id.clone()));
        }
    }
    validate_forge_choices(&patch.forge_plugins)?;
    apply_forge_choices(&mut settings.forge_plugins, &patch.forge_plugins);
    if let Some(agent) = &patch.default_agent {
        settings.default_agent = agent.clone();
    }
    if let Some(id) = &patch.theme {
        settings.theme = id.clone();
    }
    if let Some(position) = patch.rail_position {
        settings.rail_position = position;
    }
    if let Some(enabled) = patch.session_tracing {
        settings.session_tracing = enabled;
    }
    if let Some(levels) = &patch.capture_content {
        settings.capture_content = levels.clone();
    }
    if let Some(enabled) = patch.confirm_branch_delete {
        settings.confirm_branch_delete = enabled;
    }
    if let Some(enabled) = patch.cleanup_closed_issue_branches {
        settings.cleanup_closed_issue_branches = enabled;
    }
    if let Some(mode) = patch.changes_view_mode {
        settings.changes_view_mode = mode;
    }
    for (id, command) in &patch.commands {
        settings
            .commands
            .insert(id.clone(), validate_command(command)?);
    }
    for (id, model) in &patch.model_choices {
        match model {
            Some(model) => settings.model_choices.insert(id.clone(), model.clone()),
            None => settings.model_choices.remove(id),
        };
    }
    // Clearing drops the override, so the provider's own proposal applies again.
    for id in &patch.clear_commands {
        settings.commands.remove(id);
    }
    Ok(())
}
