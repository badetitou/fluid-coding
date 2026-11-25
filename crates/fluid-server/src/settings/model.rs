//! Pure model for machine-level LLM settings. No I/O, no processes, no environment reads here.

use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fmt,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

pub const GENERAL_SETTINGS_FILE: &str = "general-settings.json";
pub const DEFAULT_EFFECTIVE_COMMAND: &str = "claude -p";
pub const DEFAULT_THEME: &str = "fluid-dark";

/// Stable ids shared with the TypeScript `themeIdSchema`.
pub const THEMES: [&str; 6] = [
    "fluid-dark",
    "badetitou-light",
    "badetitou-dark",
    "solarized-light",
    "solarized-dark",
    "high-contrast",
];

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderDefinition {
    pub id: &'static str,
    pub label: &'static str,
    pub default_command: &'static str,
}

/// Stable ids and defaults. The order is the display order in the UI.
pub const PROVIDERS: [ProviderDefinition; 4] = [
    ProviderDefinition {
        id: "opencode",
        label: "opencode",
        default_command: "opencode",
    },
    ProviderDefinition {
        id: "codex",
        label: "Codex",
        default_command: "codex",
    },
    ProviderDefinition {
        id: "claude",
        label: "Claude",
        default_command: "claude",
    },
    ProviderDefinition {
        id: "copilot",
        label: "Copilot",
        default_command: "copilot",
    },
];

pub fn is_known_provider(id: &str) -> bool {
    PROVIDERS.iter().any(|provider| provider.id == id)
}

pub fn is_known_theme(id: &str) -> bool {
    THEMES.contains(&id)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettings {
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<String>,
    #[serde(default)]
    pub commands: BTreeMap<String, String>,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub rail_position: RailPosition,
}

fn default_theme() -> String {
    DEFAULT_THEME.to_string()
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            version: 1,
            selected: None,
            commands: BTreeMap::new(),
            theme: default_theme(),
            rail_position: RailPosition::default(),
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
        if !is_known_provider(&id) {
            return None;
        }
        settings
            .commands
            .insert(id, validate_command(&command).ok()?);
    }
    if let Some(id) = value.selected {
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
    /// An absent field leaves the stored theme untouched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// An absent field leaves the stored navigation position untouched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail_position: Option<RailPosition>,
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
    for (id, command) in &patch.commands {
        settings
            .commands
            .insert(id.clone(), validate_command(command)?);
    }
    Ok(())
}

/// Deterministic PATH lookup of a single program. Never spawns a process or evaluates a shell.
pub fn find_executable(path_env: Option<&OsStr>, program: &str) -> Option<PathBuf> {
    if program.is_empty() {
        return None;
    }
    if program.contains(std::path::MAIN_SEPARATOR) || program.contains('/') {
        return is_executable_file(&PathBuf::from(program)).then(|| PathBuf::from(program));
    }
    let path_env = path_env?;
    std::env::split_paths(path_env)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable_file(candidate))
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}
