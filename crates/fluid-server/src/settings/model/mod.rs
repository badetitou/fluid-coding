//! Pure model for machine-level LLM settings. No I/O, no processes, no environment reads here.
//!
//! The selected provider is the source of truth for the in-app Fluid Agent. Resolving it stays
//! pure: the agent adapter owns the process boundary.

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
    DEFAULT_EFFECTIVE_COMMAND, ModelCatalog, PROVIDERS, claude_models, command_for_model,
    is_valid_model_name, proposed_model, provider_label, selected_command,
    selected_command_with_models, upgrade_saved_command,
};
#[cfg(test)]
pub use providers::{DEFAULT_THEME, THEMES, is_known_theme};
