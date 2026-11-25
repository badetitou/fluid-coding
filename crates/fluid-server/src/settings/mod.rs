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
pub(crate) use view::{GeneralSettingsView, general_settings_path, view};

/// Reads the machine config and resolves detection against the current PATH.
pub(crate) fn view_from_environment() -> GeneralSettingsView {
    let settings = read(&general_settings_path());
    view(&settings, std::env::var_os("PATH").as_deref())
}
