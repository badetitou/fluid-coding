//! Provider catalogue, theme ids and selected-command resolution.

use std::collections::BTreeMap;

use super::general::GeneralSettings;

/// Display fallback only. Without an explicit selection the Fluid Agent refuses to run.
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderDefinition {
    pub id: &'static str,
    pub label: &'static str,
    pub default_command: &'static str,
    /// Template for providers with a discoverable model list. `{model}` is replaced with a model
    /// installed on the user's machine; no model name is ever hard-coded for them.
    pub model_command: Option<&'static str>,
}

/// Stable ids and defaults. The order is the display order in the UI.
pub const PROVIDERS: [ProviderDefinition; 5] = [
    ProviderDefinition {
        id: "opencode",
        label: "opencode",
        default_command: "opencode run --format json",
        model_command: Some("opencode run -m {model} --format json"),
    },
    ProviderDefinition {
        id: "codex",
        label: "Codex",
        default_command: "codex exec --json",
        model_command: None,
    },
    ProviderDefinition {
        id: "claude",
        label: "Claude",
        default_command: "claude -p --output-format json",
        model_command: None,
    },
    ProviderDefinition {
        id: "copilot",
        label: "Copilot",
        default_command: "copilot -p",
        model_command: None,
    },
    ProviderDefinition {
        id: "ollama",
        label: "Ollama",
        // No guessed model: the command is built from the installed list once the user saves.
        default_command: "",
        model_command: Some("ollama run {model}"),
    },
];

/// Provider id → installed model names, read from the provider's local runtime by an adapter.
pub type ModelCatalog = BTreeMap<String, Vec<String>>;

pub fn is_known_provider(id: &str) -> bool {
    PROVIDERS.iter().any(|provider| provider.id == id)
}

pub fn provider_label(id: &str) -> Option<&'static str> {
    PROVIDERS
        .iter()
        .find(|provider| provider.id == id)
        .map(|provider| provider.label)
}

/// The provider selected in General settings and the command that will actually be spawned.
/// An override wins over the provider default. No selection, or a provider with no usable command
/// (for example Ollama before a model was chosen), means no agent run.
pub fn selected_command(settings: &GeneralSettings) -> Option<(String, String)> {
    // The empty catalog keeps the agent from ever guessing a model at run time: providers without
    // model discovery still resolve to their default command, Ollama resolves to nothing.
    selected_command_with_models(settings, &ModelCatalog::new())
}

/// Resolution used by the settings view, with the models discovered on this machine. An explicit
/// command wins; otherwise a discovered model fills the provider's template; otherwise the
/// provider's own default command applies. Saving that proposal persists it as an override, so the
/// agent itself never needs to discover models.
pub fn selected_command_with_models(
    settings: &GeneralSettings,
    catalog: &ModelCatalog,
) -> Option<(String, String)> {
    let id = settings.selected.as_deref()?;
    if let Some(command) = settings.commands.get(id) {
        return (!command.trim().is_empty())
            .then(|| (id.to_string(), upgrade_saved_command(id, command)));
    }
    let provider = PROVIDERS.iter().find(|provider| provider.id == id)?;
    if let (Some(model), Some(template)) = (
        catalog.get(id).and_then(|models| models.first()),
        provider.model_command,
    ) {
        return Some((id.to_string(), template.replace("{model}", model)));
    }
    (!provider.default_command.is_empty())
        .then(|| (id.to_string(), provider.default_command.to_string()))
}

/// Commands saved by earlier builds that a current CLI rejects, mapped to their replacement.
/// Applied when a saved override is read, so existing settings files keep working.
const LEGACY_COMMANDS: [(&str, &str, &str); 1] = [(
    "opencode",
    "opencode run --output-format json",
    "opencode run --format json",
)];

/// The command to spawn for a saved override, with known legacy flags rewritten.
pub fn upgrade_saved_command(id: &str, command: &str) -> String {
    LEGACY_COMMANDS
        .iter()
        .find(|(provider, legacy, _)| *provider == id && *legacy == command.trim())
        .map_or_else(
            || command.to_string(),
            |(_, _, current)| (*current).to_string(),
        )
}

pub fn is_known_theme(id: &str) -> bool {
    THEMES.contains(&id)
}
