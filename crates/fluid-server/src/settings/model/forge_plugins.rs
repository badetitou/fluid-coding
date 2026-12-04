//! The per-provider forge plugin choice (ADR-0064). Pure: whether a plugin is installed and serves
//! the provider is the registry's question, asked by the settings route before it saves.

use std::collections::BTreeMap;

use fluid_core::ForgeKind;

use super::{error::SettingsError, providers::is_valid_agent_id};

/// The providers fluid knows, in board order. `ForgeKind` stays closed.
pub const FORGE_PROVIDERS: [ForgeKind; 2] = [ForgeKind::GitHub, ForgeKind::GitLab];

/// The registry id of the built-in plugin of a provider; the default choice.
pub fn builtin_forge_plugin(kind: ForgeKind) -> String {
    format!("forge:{}", kind.slug())
}

/// The provider a settings key names.
pub fn forge_provider(slug: &str) -> Result<ForgeKind, SettingsError> {
    slug.parse()
        .map_err(|()| SettingsError::UnknownForgeProvider(slug.to_string()))
}

/// Stored choices that still make sense: a known provider, a well-formed id, and not the built-in
/// (which is the default, so it is never stored).
pub fn sanitize_forge_plugins(choices: BTreeMap<String, String>) -> BTreeMap<String, String> {
    choices
        .into_iter()
        .filter(|(provider, plugin)| {
            forge_provider(provider).is_ok_and(|kind| {
                is_valid_agent_id(plugin) && *plugin != builtin_forge_plugin(kind)
            })
        })
        .collect()
}

/// Checks a patch's forge choices without touching the settings. `null` (None) clears a choice.
pub fn validate_forge_choices(
    patch: &BTreeMap<String, Option<String>>,
) -> Result<(), SettingsError> {
    for (provider, plugin) in patch {
        forge_provider(provider)?;
        if let Some(plugin) = plugin {
            if !is_valid_agent_id(plugin) {
                return Err(SettingsError::InvalidForgePlugin {
                    provider: provider.clone(),
                    plugin: plugin.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Applies validated choices: `null` and the built-in id both mean the default.
pub fn apply_forge_choices(
    choices: &mut BTreeMap<String, String>,
    patch: &BTreeMap<String, Option<String>>,
) {
    for (provider, plugin) in patch {
        let builtin = forge_provider(provider)
            .ok()
            .map(builtin_forge_plugin)
            .unwrap_or_default();
        match plugin {
            Some(plugin) if *plugin != builtin => choices.insert(provider.clone(), plugin.clone()),
            _ => choices.remove(provider),
        };
    }
}
