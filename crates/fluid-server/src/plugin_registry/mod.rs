//! Builds the kernel's plugin registry (ADR-0064): the built-in plugins and the manifests installed
//! in the active project register through the same `PluginRegistry::register` path.

mod bind;
mod installed;
mod process;
#[cfg(test)]
mod switch_tests;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use fluid_core::{
    AnalysisPort, ForgeKind, ForgePort, PluginManifest, PluginRefusal, PluginRegistry,
    PluginSource, PortHandle, Project, ReviewTabPluginFile, WorkspacePort, builtin_view_manifests,
    forge_manifest,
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

use crate::{AppState, agents, analysis_plugins::model_manifest, model_service::ModelService};

/// Built-in plugins. `forges` are the Forge plugins to bind (one per provider, each registered
/// under its own manifest); `None` lists the two forge manifests unbound (callers that only need
/// manifests). A built-in the registry refuses is a programming error: it is logged and returned as
/// a refusal, never dropped silently.
#[cfg(test)]
pub(crate) fn builtin_registry(
    forges: Option<Vec<Arc<dyn ForgePort>>>,
    analyses: Option<Vec<Arc<dyn AnalysisPort>>>,
) -> (PluginRegistry, Vec<PluginRefusal>) {
    builtin_registry_with(forges, analyses, builtin_workspaces())
}

/// The built-in Workspace plugins: `workspace:git`, stateless.
pub(crate) fn builtin_workspaces() -> Vec<Arc<dyn WorkspacePort>> {
    vec![Arc::new(fluid_index::GitWorkspace)]
}

/// Like `builtin_registry`, with the Workspace plugins to bind (a test registers a fake).
pub(crate) fn builtin_registry_with(
    forges: Option<Vec<Arc<dyn ForgePort>>>,
    analyses: Option<Vec<Arc<dyn AnalysisPort>>>,
    workspaces: Vec<Arc<dyn WorkspacePort>>,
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
    for workspace in workspaces {
        let manifest = workspace.manifest();
        let id = manifest.id.clone();
        let result = registry.register_bound(
            manifest,
            PluginSource::Builtin,
            PortHandle::Workspace(workspace),
        );
        note(&id, result);
    }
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
    match analyses {
        Some(analyses) => {
            for analysis in analyses {
                let manifest = analysis.manifest();
                let id = manifest.id.clone();
                let result = registry.register_bound(
                    manifest,
                    PluginSource::Builtin,
                    PortHandle::Analysis(analysis),
                );
                note(&id, result);
            }
        }
        None => {
            for manifest in [
                model_manifest(),
                fluid_index::structure_plugin_manifest(),
                fluid_index::linked_tests_plugin_manifest(),
                crate::change_shape_plugin::change_shape_manifest(),
                crate::blast_radius_plugin::blast_radius_manifest(),
                crate::ai_review::ai_review_manifest(),
            ] {
                let id = manifest.id.clone();
                note(&id, registry.register(manifest, PluginSource::Builtin));
            }
        }
    }
    // The built-in review tabs are View plugins; they bind once the analyses they read are bound.
    for manifest in builtin_view_manifests() {
        let id = manifest.id.clone();
        note(&id, registry.register(manifest, PluginSource::Builtin));
    }
    registry.bind_views();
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
pub(crate) fn read_installed(root: &Path, disabled: &BTreeSet<String>) -> Vec<ReviewTabPluginFile> {
    fluid_index::read_review_tab_plugins_except(root, disabled)
}

/// The ids the user switched off in `.fluid/plugins.json`, built-in or installed. Unreadable
/// settings are logged and nothing is treated as switched off.
pub(crate) fn read_disabled(root: &Path) -> BTreeSet<String> {
    match fluid_index::read_plugin_settings(root) {
        Ok(settings) => settings.disabled,
        Err(error) => {
            tracing::warn!("plugin settings not applied: {}", error.message);
            BTreeSet::new()
        }
    }
}

/// The manifests of every built-in plugin, bound or not, for the marketplace listing.
pub(crate) fn builtin_manifests() -> Vec<PluginManifest> {
    builtin_registry_with(None, None, builtin_workspaces())
        .0
        .all_manifests()
}

/// Builds the registry for a project root (`None` before setup: built-ins only), without a Model
/// service: tests that do not run installed process analyses.
#[cfg(test)]
pub(crate) fn snapshot(
    forges: Vec<Arc<dyn ForgePort>>,
    analyses: Vec<Arc<dyn AnalysisPort>>,
    workspaces: Vec<Arc<dyn WorkspacePort>>,
    root: Option<&Path>,
) -> PluginSnapshot {
    snapshot_with_model(forges, analyses, workspaces, root, None)
}

/// Like `snapshot`, with the Model service the installed process analyses read; without it they
/// stay unbound.
pub(crate) fn snapshot_with_model(
    forges: Vec<Arc<dyn ForgePort>>,
    analyses: Vec<Arc<dyn AnalysisPort>>,
    workspaces: Vec<Arc<dyn WorkspacePort>>,
    root: Option<&Path>,
    model: Option<&Arc<ModelService>>,
) -> PluginSnapshot {
    let disabled = root.map(read_disabled).unwrap_or_default();
    let files = root
        .map(|root| read_installed(root, &disabled))
        .unwrap_or_default();
    let (registry, refused, plugin_dirs) = build_in(
        Some(forges),
        Some(analyses),
        workspaces,
        &disabled,
        &files,
        root,
        model,
    );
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
    let analyses = crate::analysis_plugins::builtin_analyses(
        &state.inner.model,
        &state.inner.structure,
        &state.inner.ai_review,
    );
    let workspaces = builtin_workspaces();
    let model = state.inner.model.clone();
    let built = tokio::task::spawn_blocking(move || {
        snapshot_with_model(forges, analyses, workspaces, root.as_deref(), Some(&model))
    })
    .await;
    match built {
        Ok(next) => *state.inner.plugins.write().await = Arc::new(next),
        Err(error) => {
            tracing::error!(%error, "plugin registry rebuild stopped; keeping the old one")
        }
    }
}
