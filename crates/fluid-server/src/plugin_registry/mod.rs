//! Builds the kernel's plugin registry (ADR-0064): the built-in plugins and the manifests installed
//! in the active project register through the same `PluginRegistry::register` path.

mod installed;
#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use fluid_core::{
    ForgeKind, ForgePort, PluginRefusal, PluginRegistry, PluginSource, PortHandle, Project,
    ReviewTabPluginFile, forge_manifest,
};

#[cfg(test)]
pub(crate) use installed::build;
use installed::build_in;

/// Where a project's installed plugins live: `<workspace root>/.fluid/plugins`. Every caller that
/// builds or refreshes the registry uses this root, as the review tabs do.
pub(crate) fn plugin_root(project: &Project) -> PathBuf {
    PathBuf::from(&project.workspace_root)
}

#[cfg(test)]
use fluid_core::{PluginKind, PluginRuntime};

use crate::{AppState, agents};

/// Built-in plugins. `forges` are the Forge plugins to bind (one per provider, each registered
/// under its own manifest); `None` lists the two forge manifests unbound (callers that only need
/// manifests). A built-in the registry refuses is a programming error: it is logged and returned as
/// a refusal, never dropped silently.
pub(crate) fn builtin_registry(
    forges: Option<Vec<Arc<dyn ForgePort>>>,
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
    for tools in agents::builtin_tools() {
        let manifest = tools.manifest();
        let id = manifest.id.clone();
        let result =
            registry.register_bound(manifest, PluginSource::Builtin, PortHandle::Tools(tools));
        note(&id, result);
    }
    match forges {
        Some(forges) => {
            for forge in forges {
                let manifest = forge.manifest();
                let id = manifest.id.clone();
                let result = registry.register_bound(
                    manifest,
                    PluginSource::Builtin,
                    PortHandle::Forge(forge),
                );
                note(&id, result);
            }
        }
        None => {
            for kind in [ForgeKind::GitHub, ForgeKind::GitLab] {
                let manifest = forge_manifest(kind);
                let id = manifest.id.clone();
                note(&id, registry.register(manifest, PluginSource::Builtin));
            }
        }
    }
    // No Analysis trait exists yet (R4e): Structure is listed, not bound.
    let structure = fluid_index::structure_plugin_manifest();
    let id = structure.id.clone();
    note(&id, registry.register(structure, PluginSource::Builtin));
    (registry, refused)
}

/// The registry and what it refused, built once and kept in app state (ADR-0064). It is replaced as
/// a whole when the active project or its installed plugins change.
pub(crate) struct PluginSnapshot {
    pub(crate) registry: PluginRegistry,
    pub(crate) refused: Vec<PluginRefusal>,
    /// The directory of each installed plugin, by id.
    pub(crate) plugin_dirs: BTreeMap<String, PathBuf>,
}

/// The installed manifests of a project, minus the plugins the user switched off (those are not
/// read at all). Unreadable settings are logged and every plugin is read as if enabled.
pub(crate) fn read_installed(root: &Path) -> Vec<ReviewTabPluginFile> {
    let disabled = match fluid_index::read_plugin_settings(root) {
        Ok(settings) => settings.disabled,
        Err(error) => {
            tracing::warn!("plugin settings not applied: {}", error.message);
            Default::default()
        }
    };
    fluid_index::read_review_tab_plugins_except(root, &disabled)
}

/// Builds the registry for a project root (`None` before setup: built-ins only).
pub(crate) fn snapshot(forges: Vec<Arc<dyn ForgePort>>, root: Option<&Path>) -> PluginSnapshot {
    let files = root.map(read_installed).unwrap_or_default();
    let (registry, refused, plugin_dirs) = build_in(Some(forges), &files, root);
    for refusal in &refused {
        tracing::warn!(path = %refusal.path, code = ?refusal.code, "plugin refused: {}", refusal.message);
    }
    PluginSnapshot {
        registry,
        refused,
        plugin_dirs,
    }
}

/// Rebuilds the registry for `root` and swaps it into app state. Rebuilds are serialized: the lock
/// is held from reading the files to the swap, so a slow earlier rebuild cannot land after a newer
/// one and bring back a stale registry.
pub(crate) async fn refresh(state: &AppState, root: Option<PathBuf>) {
    let _order = state.inner.plugins_refresh.lock().await;
    swap(state, root).await;
}

/// Like `refresh`, for the active project: its root is read once the lock is held, so the rebuild
/// sees the project that is active when it runs.
pub(crate) async fn reload_active(state: &AppState) {
    let _order = state.inner.plugins_refresh.lock().await;
    let root = {
        let projects = state.inner.projects.read().await;
        match projects.active() {
            Some(project) if projects.is_configured() => Some(plugin_root(&project)),
            _ => None,
        }
    };
    swap(state, root).await;
}

async fn swap(state: &AppState, root: Option<PathBuf>) {
    let forges = state.forge().plugins();
    let built = tokio::task::spawn_blocking(move || snapshot(forges, root.as_deref())).await;
    match built {
        Ok(next) => *state.inner.plugins.write().await = Arc::new(next),
        Err(error) => {
            tracing::error!(%error, "plugin registry rebuild stopped; keeping the old one")
        }
    }
}
