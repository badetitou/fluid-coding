//! Pure model for machine-level LLM settings. No I/O, no processes, no environment reads here.
//!
//! The default agent is an id from the plugin registry (ADR-0064). Resolving it stays pure: the
//! agent adapter owns the process boundary.

mod capture;
mod error;
mod executable;
mod forge_plugins;
mod general;
mod providers;

pub const GENERAL_SETTINGS_FILE: &str = "general-settings.json";

pub use capture::{CaptureLevel, CaptureLevels};
pub use error::SettingsError;
pub use executable::find_executable;
pub use forge_plugins::{FORGE_PROVIDERS, builtin_forge_plugin, forge_provider};
pub use general::{
    ChangesViewMode, DetectionSource, GeneralSettings, GeneralSettingsPatch, RailPosition,
    apply_patch, sanitize,
};
pub use providers::{
    BUILTIN_AGENT_PROVIDERS, DEFAULT_EFFECTIVE_COMMAND, ModelCatalog, PROVIDERS, agent_provider,
    claude_models, is_valid_model_name, provider_label, provider_takes_model, selected_command,
    selected_provider, upgrade_saved_command,
};
#[cfg(test)]
pub use providers::{DEFAULT_THEME, THEMES, is_known_theme, is_pre_acp_command};
