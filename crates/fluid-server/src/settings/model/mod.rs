//! Pure model for machine-level LLM settings. No I/O, no processes, no environment reads here.
//!
//! The default agent is an id from the plugin registry (ADR-0064). Resolving it stays pure: the
//! agent adapter owns the process boundary.

mod executable;
mod general;
mod providers;

pub const GENERAL_SETTINGS_FILE: &str = "general-settings.json";

pub use executable::find_executable;
pub use general::{
    ChangesViewMode, DetectionSource, GeneralSettings, GeneralSettingsPatch, RailPosition,
    SettingsError, apply_patch, sanitize,
};
pub use providers::{
    BUILTIN_AGENT_PROVIDERS, DEFAULT_EFFECTIVE_COMMAND, ModelCatalog, PROVIDERS, agent_provider,
    claude_models, is_valid_model_name, provider_label, provider_takes_model, selected_command,
    selected_provider, upgrade_saved_command,
};
#[cfg(test)]
pub use providers::{DEFAULT_THEME, THEMES, is_known_theme, is_pre_acp_command};
