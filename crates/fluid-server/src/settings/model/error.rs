//! Typed errors of the general settings, and the command validation they report.

use std::fmt;

/// Shell control characters that must never reach a command string.
const FORBIDDEN_COMMAND_CHARS: &[char] = &[';', '&', '|', '$', '`', '\n', '\'', '"', '<', '>'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    UnknownProvider(String),
    InvalidAgent(String),
    UnknownTheme(String),
    InvalidCommand(String),
    InvalidModel(String),
    /// A forge provider fluid does not know (`forge` plugins serve `github` or `gitlab`).
    UnknownForgeProvider(String),
    /// A forge plugin id that is malformed, not bound, or does not serve the provider.
    InvalidForgePlugin {
        provider: String,
        plugin: String,
    },
    Io(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownProvider(id) => write!(formatter, "unknown LLM provider `{id}`"),
            Self::InvalidAgent(id) => write!(formatter, "invalid agent id `{id}`"),
            Self::UnknownTheme(id) => write!(formatter, "unknown theme `{id}`"),
            Self::InvalidCommand(command) => {
                write!(formatter, "invalid LLM command `{command}`")
            }
            Self::InvalidModel(model) => write!(formatter, "invalid model `{model}`"),
            Self::UnknownForgeProvider(id) => write!(formatter, "unknown forge provider `{id}`"),
            Self::InvalidForgePlugin { provider, plugin } => write!(
                formatter,
                "forge plugin `{plugin}` is not an installed plugin that serves `{provider}`"
            ),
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
