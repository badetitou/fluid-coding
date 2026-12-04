//! Provider catalogue, theme ids and selected-command resolution.

use std::collections::BTreeMap;

use super::general::GeneralSettings;

/// Display fallback only. Without a default agent a run that names none is refused.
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
    /// The ACP agent command (ADR-0054). The model is never part of it: the adapter applies the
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
/// agent (ADR-0054); Ollama is reached through an ACP agent configured with an Ollama model.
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

pub fn provider_label(id: &str) -> Option<&'static str> {
    PROVIDERS
        .iter()
        .find(|provider| provider.id == id)
        .map(|provider| provider.label)
}

/// The built-in ACP agents (ADR-0064) as `(agent id, provider id)`: the provider whose saved command
/// override and model choice the agent runs with. Copilot and DeepSeek Harness have no agent.
pub const BUILTIN_AGENT_PROVIDERS: [(&str, &str); 3] = [
    ("opencode", "opencode"),
    ("claude-code", "claude"),
    ("codex", "codex"),
];

/// The native offline test double: listed by the registry, never offered as a default agent.
pub const TEST_DOUBLE_AGENT: &str = "fake";

/// The provider behind a built-in agent id; `None` for any other agent.
pub fn agent_provider(agent_id: &str) -> Option<&'static str> {
    BUILTIN_AGENT_PROVIDERS
        .iter()
        .find(|(agent, _)| *agent == agent_id)
        .map(|(_, provider)| *provider)
}

/// What a provider id stored by an older build means as an agent id.
pub enum LegacyAgent {
    /// The provider's built-in agent.
    Agent(&'static str),
    /// A provider that has no agent (Copilot, DeepSeek Harness, removed Ollama).
    NoAgent,
    /// Not a provider id: already an agent id.
    NotAProvider,
}

pub fn legacy_provider_agent(id: &str) -> LegacyAgent {
    if let Some((agent, _)) = BUILTIN_AGENT_PROVIDERS
        .iter()
        .find(|(_, provider)| *provider == id)
    {
        return LegacyAgent::Agent(agent);
    }
    if is_known_provider(id) || is_removed_provider(id) {
        return LegacyAgent::NoAgent;
    }
    LegacyAgent::NotAProvider
}

/// An agent id as a plugin manifest may carry it: short, no whitespace or path syntax.
pub fn is_valid_agent_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'))
}

/// The provider behind the default agent, when it is a built-in ACP agent.
pub fn selected_provider(settings: &GeneralSettings) -> Option<&'static str> {
    agent_provider(settings.default_agent.as_deref()?)
}

/// The default agent's provider and the command that will actually be spawned. An override wins
/// over the provider default. An installed agent carries its own command in its manifest.
pub fn selected_command(settings: &GeneralSettings) -> Option<(String, String)> {
    let id = selected_provider(settings)?;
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

/// Command prefixes the one-shot CLI connectors saved before ADR-0054. An override that starts with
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

/// The Ollama provider was removed (ADR-0054); saved entries for it are ignored, not an error.
pub fn is_removed_provider(id: &str) -> bool {
    id == "ollama"
}

pub fn is_known_theme(id: &str) -> bool {
    THEMES.contains(&id)
}
