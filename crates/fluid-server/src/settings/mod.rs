//! General, machine-level settings. Project-specific settings stay in `.fluid-coding/project.json`.
//!
//! LLM selection drives the in-app Fluid Agent, but it never changes deterministic facts or writes
//! to a repo. The process boundary stays in the agent adapter.

pub(crate) mod model;
pub(crate) mod ollama;
pub(crate) mod opencode;
mod store;
mod view;

#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod store_tests;

pub(crate) use model::{
    ChangesViewMode, GeneralSettings, GeneralSettingsPatch, ModelCatalog, PROVIDERS, apply_patch,
    claude_models, command_for_model, proposed_model, provider_label, selected_command,
};
pub(crate) use store::{read, write};
#[cfg(test)]
pub(crate) use view::settings_path_in;
pub(crate) use view::{GeneralSettingsView, general_settings_path, view};
