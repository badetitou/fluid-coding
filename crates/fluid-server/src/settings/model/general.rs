//! General settings document, patch semantics, validation and typed errors.

use std::{collections::BTreeMap, fmt};

use serde::{Deserialize, Serialize};

use super::providers::{
    DEFAULT_THEME, is_known_provider, is_known_theme, is_pre_acp_command, is_removed_provider,
    is_valid_model_name, pre_acp_model, provider_takes_model,
};

/// Shell control characters that must never reach a command string.
const FORBIDDEN_COMMAND_CHARS: &[char] = &[';', '&', '|', '$', '`', '\n', '\'', '"', '<', '>'];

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<String>,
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
    /// Opt in to prompt and tool content in captured spans. Off by default.
    #[serde(default)]
    pub capture_gen_ai_content: bool,
    /// Ask before deleting a branch and its worktree from the branch selector. On by default.
    #[serde(default = "default_true")]
    pub confirm_branch_delete: bool,
    /// Flat file list or the tree shaped by `fluid-core`. The list stays the default.
    #[serde(default)]
    pub changes_view_mode: ChangesViewMode,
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
            selected: None,
            commands: BTreeMap::new(),
            model_choices: BTreeMap::new(),
            theme: default_theme(),
            rail_position: RailPosition::default(),
            session_tracing: true,
            capture_gen_ai_content: false,
            confirm_branch_delete: true,
            changes_view_mode: ChangesViewMode::List,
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
        // ADR-0053 migration: Ollama is gone, and an old one-shot command falls back to the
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
    // A saved Ollama selection reads as no selection; the UI asks the user to choose.
    if let Some(id) = value.selected.filter(|id| !is_removed_provider(id)) {
        if !is_known_provider(&id) {
            return None;
        }
        settings.selected = Some(id);
    }
    if !is_known_theme(&value.theme) {
        return None;
    }
    settings.theme = value.theme;
    settings.rail_position = value.rail_position;
    settings.session_tracing = value.session_tracing;
    settings.capture_gen_ai_content = value.capture_gen_ai_content;
    settings.confirm_branch_delete = value.confirm_branch_delete;
    settings.changes_view_mode = value.changes_view_mode;
    Some(settings)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettingsPatch {
    /// `null` clears the selection; an absent field leaves it untouched.
    #[serde(
        default,
        deserialize_with = "deserialize_selected",
        skip_serializing_if = "Option::is_none"
    )]
    pub selected: Option<Option<String>>,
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
    /// An absent field leaves content capture at its current value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture_gen_ai_content: Option<bool>,
    /// An absent field leaves the branch-delete confirmation at its current value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm_branch_delete: Option<bool>,
    /// An absent field leaves the Changes view mode untouched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes_view_mode: Option<ChangesViewMode>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    UnknownProvider(String),
    UnknownTheme(String),
    InvalidCommand(String),
    InvalidModel(String),
    Io(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownProvider(id) => write!(formatter, "unknown LLM provider `{id}`"),
            Self::UnknownTheme(id) => write!(formatter, "unknown theme `{id}`"),
            Self::InvalidCommand(command) => {
                write!(formatter, "invalid LLM command `{command}`")
            }
            Self::InvalidModel(model) => write!(formatter, "invalid model `{model}`"),
            Self::Io(message) => write!(formatter, "general settings I/O error: {message}"),
        }
    }
}

/// Commands are plain argv tokens, never a shell line.
pub fn validate_command(command: &str) -> Result<String, SettingsError> {
    let trimmed = command.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| FORBIDDEN_COMMAND_CHARS.contains(&c))
    {
        return Err(SettingsError::InvalidCommand(command.to_string()));
    }
    Ok(trimmed.to_string())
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
    if let Some(Some(id)) = &patch.selected {
        if !is_known_provider(id) {
            return Err(SettingsError::UnknownProvider(id.clone()));
        }
    }
    if let Some(id) = &patch.theme {
        if !is_known_theme(id) {
            return Err(SettingsError::UnknownTheme(id.clone()));
        }
    }
    if let Some(selected) = &patch.selected {
        settings.selected = selected.clone();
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
    if let Some(enabled) = patch.capture_gen_ai_content {
        settings.capture_gen_ai_content = enabled;
    }
    if let Some(enabled) = patch.confirm_branch_delete {
        settings.confirm_branch_delete = enabled;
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
