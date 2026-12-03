//! Builds the kernel's plugin registry (ADR-0064): the built-in plugins and the manifests installed
//! in the active project register through the same `PluginRegistry::register` path.

use std::sync::Arc;

use fluid_core::{
    ForgeKind, ForgePort, PluginRefusal, PluginRegistry, PluginSource, PortHandle,
    ReviewTabPluginFile, forge_manifest,
};

use crate::agents;

/// Built-in plugins. `forge` is the service that backs both forge manifests; `None` lists them
/// unbound (callers that only need manifests). A built-in the registry refuses is a programming
/// error: it is logged and returned as a refusal, never dropped silently.
pub(crate) fn builtin_registry(
    forge: Option<Arc<dyn ForgePort>>,
) -> (PluginRegistry, Vec<PluginRefusal>) {
    let mut registry = PluginRegistry::default();
    let mut refused = Vec::new();
    let mut note = |id: &str, result: Result<(), fluid_core::PluginRegistryError>| {
        if let Err(error) = result {
            tracing::error!(plugin = id, %error, "built-in plugin refused by the registry");
            refused.push(PluginRefusal {
                path: format!("builtin:{id}"),
                code: error.code(),
                message: error.to_string(),
            });
        }
    };
    for agent in agents::builtin_agents() {
        let manifest = agent.manifest();
        let id = manifest.id.clone();
        let result =
            registry.register_bound(manifest, PluginSource::Builtin, PortHandle::Agent(agent));
        note(&id, result);
    }
    for kind in [ForgeKind::GitHub, ForgeKind::GitLab] {
        let manifest = forge_manifest(kind);
        let id = manifest.id.clone();
        let result = match &forge {
            Some(forge) => registry.register_bound(
                manifest,
                PluginSource::Builtin,
                PortHandle::Forge(forge.clone()),
            ),
            None => registry.register(manifest, PluginSource::Builtin),
        };
        note(&id, result);
    }
    // No Analysis trait exists yet (R4e): Structure is listed, not bound.
    let structure = fluid_index::structure_plugin_manifest();
    let id = structure.id.clone();
    note(&id, registry.register(structure, PluginSource::Builtin));
    (registry, refused)
}

/// Built-ins first, then the installed manifests. Every refusal is returned for the listing.
pub(crate) fn build(
    forge: Option<Arc<dyn ForgePort>>,
    installed: &[ReviewTabPluginFile],
) -> (PluginRegistry, Vec<PluginRefusal>) {
    let (mut registry, mut refused) = builtin_registry(forge);
    refused.extend(registry.load_installed(installed));
    (registry, refused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::{PluginKind, PluginRefusalCode};

    fn file(path: &str, text: &str) -> ReviewTabPluginFile {
        ReviewTabPluginFile {
            path: path.into(),
            contents: Ok(text.into()),
        }
    }

    #[test]
    fn builtins_register_on_their_ports_with_agents_and_forges_bound() {
        let (registry, refused) = builtin_registry(None);
        assert!(refused.is_empty(), "{refused:?}");
        assert_eq!(
            registry.ids(PluginKind::Agent),
            ["fluid", "fake", "opencode", "claude-code"]
        );
        assert_eq!(
            registry.ids(PluginKind::Forge),
            ["forge:github", "forge:gitlab"]
        );
        assert_eq!(registry.ids(PluginKind::Analysis), ["structure"]);
        assert!(registry.agent("fake").is_some());
        assert!(registry.forge("forge:github").is_none(), "no service given");
        assert!(!registry.is_bound("structure"));
    }

    #[test]
    fn installed_manifests_join_unbound_and_a_bad_one_is_refused() {
        let (registry, refused) = build(
            None,
            &[
                file(
                    ".fluid/plugins/lint/plugin.json",
                    r#"{"id":"lint","label":"Lint","kind":"analysis","version":"1.0.0","runtime":"wasm"}"#,
                ),
                file(
                    ".fluid/plugins/dup/plugin.json",
                    r#"{"id":"fake","label":"Dup","kind":"tools","version":"1.0.0","runtime":"process"}"#,
                ),
            ],
        );
        assert_eq!(registry.ids(PluginKind::Analysis), ["structure", "lint"]);
        assert!(!registry.is_bound("lint"));
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].code, PluginRefusalCode::DuplicateId);
    }
}
