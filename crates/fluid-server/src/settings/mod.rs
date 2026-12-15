//! General, machine-level settings. Project-specific settings stay in `.fluid-coding/project.json`.
//!
//! The default agent and the provider commands drive agent runs, but never change deterministic
//! facts or write to a repo. The process boundary stays in the agent adapter.

mod forge_view;
pub(crate) mod model;
pub(crate) mod opencode;
mod store;
mod view;

#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod store_tests;

pub(crate) use forge_view::{check_forge_choices, forge_views};
pub(crate) use model::{
    CaptureLevel, CaptureLevels, GeneralSettings, GeneralSettingsPatch, ModelCatalog, apply_patch,
    claude_models,
};
pub(crate) use store::{read, write};
#[cfg(test)]
pub(crate) use view::settings_path_in;
pub(crate) use view::{AgentChoice, GeneralSettingsView, general_settings_path, view};
