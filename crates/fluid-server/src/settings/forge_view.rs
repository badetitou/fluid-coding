//! The forge plugin choice as the settings view shows it, and the registry check a save needs.
//! The model stays pure; whether a plugin is bound and serves a provider is asked here.

use std::collections::BTreeMap;

use fluid_core::{ForgeKind, PluginKind, PluginRegistry};
use serde::{Deserialize, Serialize};

use super::model::{FORGE_PROVIDERS, SettingsError, builtin_forge_plugin, forge_provider};

/// One bound Forge plugin that serves a provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgePluginChoice {
    pub id: String,
    pub label: String,
}

/// The forge plugin choice for one provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgeProviderView {
    /// `github` or `gitlab`.
    pub provider: String,
    /// The plugin that serves the provider's accounts: the saved choice, else the built-in.
    pub selected: String,
    /// Bound Forge plugins that declare this provider, the built-in first.
    pub plugins: Vec<ForgePluginChoice>,
    /// Why `selected` cannot serve accounts now (uninstalled, unbound); `None` when it can.
    pub error: Option<String>,
}

fn serves(registry: &PluginRegistry, id: &str, kind: ForgeKind) -> bool {
    registry
        .forge(id)
        .is_some_and(|plugin| plugin.kind() == kind)
}

/// One entry per known provider, from the saved choices and the registry of this request.
pub fn forge_views(
    chosen: &BTreeMap<String, String>,
    registry: &PluginRegistry,
) -> Vec<ForgeProviderView> {
    FORGE_PROVIDERS
        .into_iter()
        .map(|kind| {
            let builtin = builtin_forge_plugin(kind);
            let selected = chosen
                .get(kind.slug())
                .cloned()
                .unwrap_or_else(|| builtin.clone());
            let mut plugins: Vec<ForgePluginChoice> = registry
                .manifests(PluginKind::Forge)
                .filter(|manifest| serves(registry, &manifest.id, kind))
                .map(|manifest| ForgePluginChoice {
                    id: manifest.id.clone(),
                    label: manifest.label.clone(),
                })
                .collect();
            plugins.sort_by_key(|plugin| plugin.id != builtin);
            let error = (!serves(registry, &selected, kind)).then(|| {
                format!(
                    "the forge plugin {selected} is not installed or does not serve {}",
                    kind.slug()
                )
            });
            ForgeProviderView {
                provider: kind.slug().to_string(),
                selected,
                plugins,
                error,
            }
        })
        .collect()
}

/// Refuses a patch that picks a plugin that is not bound or does not serve the provider.
/// `null` and the built-in id always pass: they mean the default.
pub fn check_forge_choices(
    patch: &BTreeMap<String, Option<String>>,
    registry: &PluginRegistry,
) -> Result<(), SettingsError> {
    for (slug, plugin) in patch {
        let kind = forge_provider(slug)?;
        let Some(plugin) = plugin else { continue };
        if *plugin != builtin_forge_plugin(kind) && !serves(registry, plugin, kind) {
            return Err(SettingsError::InvalidForgePlugin {
                provider: slug.clone(),
                plugin: plugin.clone(),
            });
        }
    }
    Ok(())
}
