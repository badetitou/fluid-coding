use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::{CatalogEntry, PluginCatalog, PluginSettings};

/// One catalog plugin with what this project has done about it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MarketplacePlugin {
    pub id: String,
    pub version: String,
    pub description: String,
    pub source: String,
    pub checksum: String,
    pub installed: bool,
    /// Version of the manifest in `.fluid/plugins/<id>/`, when installed.
    pub installed_version: Option<String>,
    /// Installed and not switched off. Never true for a plugin that is not installed.
    pub enabled: bool,
}

/// `POST /api/plugins/{id}/enable|disable`: the plugin and its new state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginToggle {
    pub id: String,
    pub enabled: bool,
}

/// `GET /api/plugins/marketplace`: the catalog in its own order, merged with the project's state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceView {
    /// `None` when `.fluid/plugins.json` names no catalog.
    pub catalog_url: Option<String>,
    pub plugins: Vec<MarketplacePlugin>,
}

/// `installed` maps each installed plugin id to its manifest version. Pure: the server reads the
/// files and passes what it found.
pub fn build_marketplace_view(
    catalog_url: Option<String>,
    catalog: &PluginCatalog,
    settings: &PluginSettings,
    installed: &BTreeMap<String, String>,
) -> MarketplaceView {
    let plugins = catalog
        .plugins
        .iter()
        .map(|entry| plugin_row(entry, settings, installed))
        .collect();
    MarketplaceView {
        catalog_url,
        plugins,
    }
}

fn plugin_row(
    entry: &CatalogEntry,
    settings: &PluginSettings,
    installed: &BTreeMap<String, String>,
) -> MarketplacePlugin {
    marketplace_plugin(entry, settings, installed.get(&entry.id).cloned())
}

/// One catalog entry with the installed version it has here (`None` when not installed). Install
/// uses it to answer with the row it just made.
pub fn marketplace_plugin(
    entry: &CatalogEntry,
    settings: &PluginSettings,
    installed_version: Option<String>,
) -> MarketplacePlugin {
    MarketplacePlugin {
        id: entry.id.clone(),
        version: entry.version.clone(),
        description: entry.description.clone(),
        source: entry.source.clone(),
        checksum: entry.checksum.clone(),
        installed: installed_version.is_some(),
        enabled: installed_version.is_some() && settings.is_enabled(&entry.id),
        installed_version,
    }
}
