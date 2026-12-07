//! `.fluid/plugins.json`: the project's plugin settings. It names the catalog, lists the plugins the
//! user turned off, and stores each plugin's options. A plugin is enabled unless it is listed in
//! `disabled`, so an installed plugin works without an entry here.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use super::{MarketplaceError, MarketplaceErrorCode};
use crate::plugins::review_tab::valid_id;

pub const PLUGIN_SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginSettings {
    #[serde(default = "settings_version")]
    pub version: u32,
    /// Catalog location: an `http(s)` URL. Absent means the project has no marketplace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_url: Option<String>,
    /// Ids of installed plugins the user switched off. Sorted, so the file diffs cleanly.
    #[serde(default)]
    pub disabled: BTreeSet<String>,
    /// Options of the plugins that have any. Absent means every plugin keeps its defaults.
    #[serde(default, skip_serializing_if = "PerPluginSettings::is_default")]
    pub plugin_settings: PerPluginSettings,
}

/// Per-plugin options, keyed by plugin id. Unknown ids and fields are refused, like every other
/// field of this file.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PerPluginSettings {
    #[serde(default, skip_serializing_if = "StructureSettings::is_default")]
    pub structure: StructureSettings,
}

impl PerPluginSettings {
    fn is_default(&self) -> bool {
        self.structure.is_default()
    }
}

/// The Structure plugin's project options.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructureSettings {
    /// Graph the whole Model instead of the capped view. Absent means `false` (the cap applies).
    #[serde(default)]
    pub show_all_nodes: bool,
}

impl StructureSettings {
    fn is_default(&self) -> bool {
        !self.show_all_nodes
    }
}

fn settings_version() -> u32 {
    PLUGIN_SETTINGS_VERSION
}

impl Default for PluginSettings {
    fn default() -> Self {
        Self {
            version: PLUGIN_SETTINGS_VERSION,
            catalog_url: None,
            disabled: BTreeSet::new(),
            plugin_settings: PerPluginSettings::default(),
        }
    }
}

impl PluginSettings {
    pub fn is_enabled(&self, id: &str) -> bool {
        !self.disabled.contains(id)
    }

    /// Records the switch. The caller has checked that the plugin is installed and the id valid.
    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        if enabled {
            self.disabled.remove(id);
        } else {
            self.disabled.insert(id.to_string());
        }
    }

    /// Whether the Structure graph shows every node; absent means capped.
    pub fn show_all_nodes(&self) -> bool {
        self.plugin_settings.structure.show_all_nodes
    }

    /// Records the Structure graph choice. `false` removes the entry, so the file keeps its default shape.
    pub fn set_show_all_nodes(&mut self, show_all_nodes: bool) {
        self.plugin_settings.structure.show_all_nodes = show_all_nodes;
    }
}

/// An id the user may switch off: an installed plugin's id, or a built-in's, which may carry a
/// `kind:` prefix (`forge:github`). Never a path: no slash, dot or uppercase.
pub(crate) fn valid_switch_id(id: &str) -> bool {
    match id.split_once(':') {
        Some((kind, name)) => valid_id(kind) && valid_id(name) && !name.contains(':'),
        None => valid_id(id),
    }
}

fn invalid(message: impl Into<String>) -> MarketplaceError {
    MarketplaceError::new(MarketplaceErrorCode::InvalidSettings, message)
}

/// Parse and validate `.fluid/plugins.json`. Never panics on hostile input.
pub fn parse_plugin_settings(text: &str) -> Result<PluginSettings, MarketplaceError> {
    let settings: PluginSettings = serde_json::from_str(text)
        .map_err(|error| invalid(format!("plugins.json is not valid JSON: {error}")))?;
    if settings.version != PLUGIN_SETTINGS_VERSION {
        return Err(invalid(format!(
            "plugins.json version {} is not supported; expected {PLUGIN_SETTINGS_VERSION}",
            settings.version
        )));
    }
    if let Some(url) = &settings.catalog_url {
        let url_ok = (url.starts_with("https://") || url.starts_with("http://"))
            && !url.chars().any(char::is_whitespace);
        if !url_ok {
            return Err(invalid("catalogUrl must be an http(s) URL without spaces"));
        }
    }
    if let Some(id) = settings.disabled.iter().find(|id| !valid_switch_id(id)) {
        return Err(invalid(format!("disabled plugin id `{id}` is not valid")));
    }
    Ok(settings)
}

/// The file text: pretty JSON with a trailing newline.
pub fn serialize_plugin_settings(settings: &PluginSettings) -> Result<String, MarketplaceError> {
    let mut text = serde_json::to_string_pretty(settings)
        .map_err(|error| invalid(format!("plugins.json cannot be written: {error}")))?;
    text.push('\n');
    Ok(text)
}
