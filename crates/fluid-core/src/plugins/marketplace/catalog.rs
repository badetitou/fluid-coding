//! The plugin catalog: a JSON index, fetched from the URL the project names, that lists installable
//! review-tab plugins. Each entry says where the manifest lives and the SHA-256 it must have.
//!
//! ```json
//! { "version": 1, "plugins": [
//!   { "id": "core-structure", "version": "1.2.0", "description": "…",
//!     "source": "https://example.com/core-structure/plugin.json", "checksum": "<64 hex>" }
//! ] }
//! ```

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::{MarketplaceError, MarketplaceErrorCode, checksum::valid_checksum};
use crate::plugins::review_tab::{valid_id, valid_version};

pub const PLUGIN_CATALOG_VERSION: u32 = 1;
pub const MAX_CATALOG_DESCRIPTION: usize = 240;
pub const MAX_CATALOG_SOURCE_LENGTH: usize = 2048;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogEntry {
    pub id: String,
    pub version: String,
    pub description: String,
    /// `http(s)` URL of the plugin's `plugin.json`.
    pub source: String,
    /// Lowercase hex SHA-256 of the bytes at `source`.
    pub checksum: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginCatalog {
    pub version: u32,
    pub plugins: Vec<CatalogEntry>,
}

impl PluginCatalog {
    pub fn entry(&self, id: &str) -> Option<&CatalogEntry> {
        self.plugins.iter().find(|entry| entry.id == id)
    }
}

fn invalid(message: impl Into<String>) -> MarketplaceError {
    MarketplaceError::new(MarketplaceErrorCode::InvalidCatalog, message)
}

fn validate_entry(entry: &CatalogEntry) -> Result<(), MarketplaceError> {
    if !valid_id(&entry.id) {
        return Err(invalid(format!(
            "plugin id `{}` must be lowercase letters, digits and dashes",
            entry.id
        )));
    }
    if !valid_version(&entry.version) {
        return Err(invalid(format!(
            "version `{}` of plugin `{}` must be MAJOR.MINOR.PATCH",
            entry.version, entry.id
        )));
    }
    if entry.description.trim().is_empty() {
        return Err(invalid(format!("plugin `{}` has no description", entry.id)));
    }
    if entry.description.chars().count() > MAX_CATALOG_DESCRIPTION {
        return Err(invalid(format!(
            "description of plugin `{}` must be at most {MAX_CATALOG_DESCRIPTION} characters",
            entry.id
        )));
    }
    let source_ok = (entry.source.starts_with("https://") || entry.source.starts_with("http://"))
        && entry.source.len() <= MAX_CATALOG_SOURCE_LENGTH
        && !entry.source.chars().any(char::is_whitespace);
    if !source_ok {
        return Err(invalid(format!(
            "source of plugin `{}` must be an http(s) URL without spaces",
            entry.id
        )));
    }
    if !valid_checksum(&entry.checksum) {
        return Err(invalid(format!(
            "checksum of plugin `{}` must be 64 lowercase hex digits",
            entry.id
        )));
    }
    Ok(())
}

/// Parse and validate a catalog file's text. Never panics on hostile input; a duplicate id is
/// refused, because install would not know which entry to trust.
pub fn parse_plugin_catalog(text: &str) -> Result<PluginCatalog, MarketplaceError> {
    let catalog: PluginCatalog = serde_json::from_str(text)
        .map_err(|error| invalid(format!("catalog is not valid JSON: {error}")))?;
    if catalog.version != PLUGIN_CATALOG_VERSION {
        return Err(invalid(format!(
            "catalog version {} is not supported; expected {PLUGIN_CATALOG_VERSION}",
            catalog.version
        )));
    }
    let mut seen = HashSet::with_capacity(catalog.plugins.len());
    for entry in &catalog.plugins {
        validate_entry(entry)?;
        if !seen.insert(entry.id.as_str()) {
            return Err(invalid(format!("plugin id `{}` is listed twice", entry.id)));
        }
    }
    Ok(catalog)
}
