//! Provider catalogue, theme ids and selected-command resolution.

use std::collections::BTreeMap;

use super::general::GeneralSettings;

/// Display fallback only. Without an explicit selection the Fluid Agent refuses to run.
pub const DEFAULT_EFFECTIVE_COMMAND: &str = "claude-agent-acp";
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderDefinition {
    pub id: &'static str,
    pub label: &'static str,
    /// The ACP agent command (ADR-0053). The model is never part of it: the adapter applies the
    /// model chosen in the chat through ACP.
    pub default_command: &'static str,
    /// Whether the chat can pick a model for this provider: its list comes from the user's machine
    /// (opencode) or from the known aliases (Claude).
    pub takes_model: bool,
    /// Whether the model list is read from the user's machine (opencode). Claude's known aliases
    /// are offered as explicit choices.
    pub models_installed: bool,
    /// How to install the ACP adapter when the provider is not an ACP agent by itself.
    pub install_hint: Option<&'static str>,
}

const MAX_MODEL_NAME_LEN: usize = 160;

/// Model aliases the Claude adapter accepts. The chat selector lists them next to "default"
/// (which leaves the adapter's own model in place).
pub const CLAUDE_MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];

/// The catalog entry for Claude, shaped like the installed-model lists of the other providers.
pub fn claude_models() -> Vec<String> {
    CLAUDE_MODELS
        .iter()
        .map(|model| (*model).to_string())
        .collect()
}

/// Stable ids and defaults. The order is the display order in the UI. Every command is an ACP
/// agent (ADR-0053); Ollama is reached through an ACP agent configured with an Ollama model.
pub const PROVIDERS: [ProviderDefinition; 5] = [
    ProviderDefinition {
        id: "opencode",
        label: "opencode",
        default_command: "opencode acp",
        takes_model: true,
        models_installed: true,
        install_hint: None,
    },
    ProviderDefinition {
        id: "codex",
        label: "Codex",
        default_command: "codex-acp",
        takes_model: false,
        models_installed: false,
        install_hint: Some("npm i -g @agentclientprotocol/codex-acp"),
    },
    ProviderDefinition {
        id: "claude",
        label: "Claude",
        default_command: "claude-agent-acp",
        takes_model: true,
        models_installed: false,
        install_hint: Some("npm i -g @agentclientprotocol/claude-agent-acp"),
    },
    ProviderDefinition {
        id: "copilot",
        label: "Copilot",
        default_command: "copilot --acp",
        takes_model: false,
        models_installed: false,
        install_hint: None,
    },
    ProviderDefinition {
        id: "dsh",
        label: "DeepSeek Harness",
        default_command: "dsh --profile acp",
        takes_model: false,
        models_installed: false,
        install_hint: None,
    },
];

/// Provider id → installed model names, read from the provider's local runtime by an adapter.
pub type ModelCatalog = BTreeMap<String, Vec<String>>;

pub fn is_known_provider(id: &str) -> bool {
    PROVIDERS.iter().any(|provider| provider.id == id)
}

/// A model name that is safe to put in a command template: no whitespace, quotes or shell syntax.
pub fn is_valid_model_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_MODEL_NAME_LEN
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '/' | '-'))
}

/// The command for one run with a model chosen in the chat. Over ACP the model is not part of the
/// command: the adapter applies it (ADR-0053), so this validates the name and returns the
/// provider's ACP command unchanged. Branch 3 of ADR-0053 replaces the call in the Fluid Agent.
pub fn command_for_model(provider_id: &str, model: &str) -> Result<String, String> {
    if !is_valid_model_name(model) {
        return Err(format!("invalid model name: {model}"));
    }
    let provider = PROVIDERS
        .iter()
        .find(|provider| provider.id == provider_id)
        .ok_or_else(|| format!("unknown provider: {provider_id}"))?;
    if !provider.takes_model {
        return Err(format!("{} does not take a model", provider.label));
    }
    Ok(provider.default_command.to_string())
}

pub fn provider_label(id: &str) -> Option<&'static str> {
    PROVIDERS
        .iter()
        .find(|provider| provider.id == id)
        .map(|provider| provider.label)
}

/// The provider selected in General settings and the command that will actually be spawned.
/// An override wins over the provider default. No selection means no agent run.
pub fn selected_command(settings: &GeneralSettings) -> Option<(String, String)> {
    let id = settings.selected.as_deref()?;
    if let Some(command) = settings.commands.get(id) {
        return (!command.trim().is_empty())
            .then(|| (id.to_string(), upgrade_saved_command(id, command)));
    }
    let provider = PROVIDERS.iter().find(|provider| provider.id == id)?;
    Some((id.to_string(), provider.default_command.to_string()))
}

/// Commands saved by earlier builds that a current CLI rejects, mapped to their replacement.
const LEGACY_COMMANDS: [(&str, &str, &str); 1] = [(
    "opencode",
    "opencode run --output-format json",
    "opencode run --format json",
)];

/// The command to spawn for a saved override, with known legacy flags rewritten. Pre-ACP
/// overrides never reach it: [`is_pre_acp_command`] drops them when the file is read.
pub fn upgrade_saved_command(id: &str, command: &str) -> String {
    LEGACY_COMMANDS
        .iter()
        .find(|(provider, legacy, _)| *provider == id && *legacy == command.trim())
        .map_or_else(
            || command.to_string(),
            |(_, _, current)| (*current).to_string(),
        )
}

/// Command prefixes the one-shot CLI connectors saved before ADR-0053. An override that starts with
/// one of them is replaced by the provider's ACP default when the settings file is read.
const PRE_ACP_PREFIXES: [(&str, &str); 4] = [
    ("opencode", "opencode run"),
    ("claude", "claude -p"),
    ("codex", "codex exec"),
    ("copilot", "copilot -p"),
];

/// Whether a saved override is an old non-ACP command of a known provider.
pub fn is_pre_acp_command(id: &str, command: &str) -> bool {
    let command = command.trim();
    PRE_ACP_PREFIXES.iter().any(|(provider, prefix)| {
        *provider == id
            && command
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

/// The model a pre-ACP command named with `-m` or `--model`, so an old choice survives the move to
/// ACP, where the model is no longer part of the command.
pub fn pre_acp_model(id: &str, command: &str) -> Option<String> {
    if !is_pre_acp_command(id, command) || !provider_takes_model(id) {
        return None;
    }
    let mut tokens = command.split_whitespace();
    tokens.find(|token| matches!(*token, "-m" | "--model"))?;
    tokens
        .next()
        .filter(|model| is_valid_model_name(model))
        .map(str::to_string)
}

/// Whether the chat can pick a model for this provider.
pub fn provider_takes_model(id: &str) -> bool {
    PROVIDERS
        .iter()
        .any(|provider| provider.id == id && provider.takes_model)
}

/// The Ollama provider was removed (ADR-0053); saved entries for it are ignored, not an error.
pub fn is_removed_provider(id: &str) -> bool {
    id == "ollama"
}

pub fn is_known_theme(id: &str) -> bool {
    THEMES.contains(&id)
}
