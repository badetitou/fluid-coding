//! General, machine-level settings. Project-specific settings stay in `.fluid-coding/project.json`.
//!
//! LLM selection is enrichment only: it never changes deterministic facts or writes to a repo.

pub(crate) mod model;
mod store;
mod view;

#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod store_tests;

pub(crate) use model::{GeneralSettingsPatch, apply_patch};
pub(crate) use store::{read, write};
#[cfg(test)]
pub(crate) use view::settings_path_in;
pub(crate) use view::{GeneralSettingsView, general_settings_path, view};
