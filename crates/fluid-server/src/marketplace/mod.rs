//! Plugin marketplace on the server: fetches the project's catalog, installs a manifest into
//! `.fluid/plugins/<id>/` after its checksum and identity check, and records enable/disable in
//! `.fluid/plugins.json`. Rules are pure in `fluid-core`; file I/O is in `fluid-index`; this module
//! sequences them and maps nothing to HTTP (the routes do that).

mod fetch;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use fluid_core::{
    MarketplaceError, MarketplaceErrorCode, MarketplacePlugin, MarketplaceView, PerPluginSettings,
    PluginSettings, PluginToggle, build_builtin_plugins, build_marketplace_view,
    is_required_builtin, marketplace_plugin, parse_review_tab_manifest, verify_checksum,
};
use fluid_index::{
    MAX_PLUGIN_MANIFEST_BYTES, install_manifest, installed_plugins, is_installed,
    read_plugin_settings, write_plugin_settings,
};

use crate::plugin_registry::builtin_manifests;
use fetch::{fetch_bytes, fetch_catalog};

fn not_configured() -> MarketplaceError {
    MarketplaceError::new(
        MarketplaceErrorCode::NotConfigured,
        "this project names no plugin catalog in .fluid/plugins.json",
    )
}

/// Runs blocking file I/O off the async runtime. A panicked or cancelled task is an I/O failure.
async fn blocking<T, F>(work: F) -> Result<T, MarketplaceError>
where
    F: FnOnce() -> Result<T, MarketplaceError> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(work).await.map_err(|error| {
        MarketplaceError::new(
            MarketplaceErrorCode::Io,
            format!("plugin file task stopped: {error}"),
        )
    })?
}

/// `GET /api/plugins/marketplace`. With no catalog URL the view is empty, not an error.
pub(crate) async fn view(root: PathBuf) -> Result<MarketplaceView, MarketplaceError> {
    let (settings, installed) =
        blocking(move || Ok((read_plugin_settings(&root)?, installed_plugins(&root)?))).await?;
    let builtins = build_builtin_plugins(&builtin_manifests(), &settings);
    let Some(url) = settings.catalog_url.clone() else {
        return Ok(MarketplaceView {
            catalog_url: None,
            plugins: Vec::new(),
            builtins,
            plugin_settings: settings.plugin_settings.clone(),
        });
    };
    let catalog = fetch_catalog(&url).await?;
    Ok(MarketplaceView {
        builtins,
        ..build_marketplace_view(Some(url), &catalog, &settings, &installed)
    })
}

/// `GET /api/plugins/settings`: the per-plugin options this project persists.
pub(crate) async fn plugin_settings(
    root: PathBuf,
) -> Result<PerPluginSettings, MarketplaceError> {
    blocking(move || Ok(read_plugin_settings(&root)?.plugin_settings)).await
}

/// `PUT /api/plugins/settings`: replace the per-plugin options and keep the rest of the file intact.
pub(crate) async fn update_plugin_settings(
    root: PathBuf,
    plugin_settings: PerPluginSettings,
) -> Result<PerPluginSettings, MarketplaceError> {
    blocking(move || {
        let mut settings = read_plugin_settings(&root)?;
        settings.plugin_settings = plugin_settings;
        write_plugin_settings(&root, &settings)?;
        Ok(settings.plugin_settings)
    })
    .await
}

/// `POST /api/plugins/{id}/install`: fetch the manifest the catalog names, check its checksum, check
/// it is the plugin the catalog promised, then write it. Nothing is written before every check passes.
pub(crate) async fn install(
    root: PathBuf,
    id: String,
) -> Result<MarketplacePlugin, MarketplaceError> {
    let settings_root = root.clone();
    let settings = blocking(move || read_plugin_settings(&settings_root)).await?;
    let url = settings.catalog_url.clone().ok_or_else(not_configured)?;
    let catalog = fetch_catalog(&url).await?;
    let entry = catalog.entry(&id).cloned().ok_or_else(|| {
        MarketplaceError::new(
            MarketplaceErrorCode::NotInCatalog,
            format!("plugin `{id}` is not in the catalog"),
        )
    })?;

    let bytes = fetch_bytes(
        &entry.source,
        MAX_PLUGIN_MANIFEST_BYTES as usize,
        MarketplaceErrorCode::DownloadFailed,
    )
    .await?;
    verify_checksum(&bytes, &entry.checksum)?;
    let text = String::from_utf8(bytes).map_err(|_| {
        MarketplaceError::new(
            MarketplaceErrorCode::InvalidManifest,
            "the plugin manifest is not UTF-8 text",
        )
    })?;
    let manifest = parse_review_tab_manifest(&text).map_err(|error| {
        MarketplaceError::new(MarketplaceErrorCode::InvalidManifest, error.message)
    })?;
    if manifest.id != entry.id || manifest.version != entry.version {
        return Err(MarketplaceError::new(
            MarketplaceErrorCode::ManifestMismatch,
            format!(
                "the manifest declares {} {}, but the catalog lists {} {}",
                manifest.id, manifest.version, entry.id, entry.version
            ),
        ));
    }

    let installed_version = manifest.version.clone();
    blocking(move || install_manifest(&root, &id, &text)).await?;
    Ok(marketplace_plugin(
        &entry,
        &settings,
        Some(installed_version),
    ))
}

/// `POST /api/plugins/{id}/enable|disable`. Needs only the local install (or a built-in), not the
/// catalog, so a switch still works while the catalog is offline.
pub(crate) async fn set_enabled(
    root: PathBuf,
    id: String,
    enabled: bool,
) -> Result<PluginToggle, MarketplaceError> {
    blocking(move || {
        let builtin = builtin_manifests()
            .into_iter()
            .find(|manifest| manifest.id == id);
        if let Some(manifest) = &builtin
            && is_required_builtin(manifest.kind)
        {
            return Err(MarketplaceError::new(
                MarketplaceErrorCode::Required,
                format!("`{id}` is required and cannot be switched off"),
            ));
        }
        if builtin.is_none() && !is_installed(&root, &id) {
            return Err(MarketplaceError::new(
                MarketplaceErrorCode::NotInstalled,
                format!("plugin `{id}` is not installed"),
            ));
        }
        let mut settings: PluginSettings = read_plugin_settings(&root)?;
        settings.set_enabled(&id, enabled);
        write_plugin_settings(&root, &settings)?;
        Ok(PluginToggle { id, enabled })
    })
    .await
}
