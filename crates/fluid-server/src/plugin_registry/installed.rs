//! Installed plugins: their manifests register next to the built-ins, then the ones whose port has a
//! command-based implementation (Agent, Tools) are bound, with each plugin's directory by id.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use fluid_core::{
    AnalysisPort, ESCAPES_PLUGIN_DIR, ForgePort, PluginKind, PluginRefusal, PluginRegistry,
    PluginRuntime, PortHandle, ReviewTabPluginFile, WorkspacePort, escapes_plugin_dir,
    parse_installed_manifest,
};

use super::builtin_registry_with;
use crate::agents;

/// Binds every installed agent that declares an ACP command to the same adapter the built-ins use.
/// One without a command stays listed, unbound.
pub(super) fn bind_installed_agents(
    registry: &mut PluginRegistry,
    plugin_dirs: &BTreeMap<String, PathBuf>,
) {
    let unbound: Vec<_> = registry
        .manifests(PluginKind::Agent)
        .filter(|manifest| {
            manifest.runtime == PluginRuntime::Process && !registry.is_bound(&manifest.id)
        })
        .cloned()
        .collect();
    for manifest in unbound {
        let id = manifest.id.clone();
        let dir = plugin_dirs.get(&id).map(PathBuf::as_path);
        if agents::manifest_command(&manifest).is_some_and(|command| escapes_plugin_dir(&command)) {
            tracing::warn!(plugin = %id, "installed agent command leaves its directory; left unbound");
            registry.note_unbound(&id, ESCAPES_PLUGIN_DIR);
            continue;
        }
        let Some(agent) = agents::ConfiguredAgent::from_manifest(manifest, dir) else {
            tracing::warn!(plugin = %id, "installed agent declares no ACP command; left unbound");
            continue;
        };
        if let Err(error) = registry.bind(&id, PortHandle::Agent(Arc::new(agent))) {
            tracing::error!(plugin = %id, %error, "installed agent could not be bound");
        }
    }
}

/// Binds every installed `process` Tools plugin whose config carries a command. One without a
/// command stays listed, unbound, with the reason.
fn bind_installed_tools(registry: &mut PluginRegistry, plugin_dirs: &BTreeMap<String, PathBuf>) {
    let unbound: Vec<_> = registry
        .manifests(PluginKind::Tools)
        .filter(|manifest| {
            manifest.runtime == PluginRuntime::Process && !registry.is_bound(&manifest.id)
        })
        .cloned()
        .collect();
    for manifest in unbound {
        let id = manifest.id.clone();
        let dir = plugin_dirs.get(&id).map(PathBuf::as_path);
        match agents::ConfiguredTools::from_manifest(manifest, dir) {
            Ok(tools) => {
                if let Err(error) = registry.bind(&id, PortHandle::Tools(Arc::new(tools))) {
                    tracing::error!(plugin = %id, %error, "installed tool server could not be bound");
                }
            }
            Err(reason) => {
                tracing::warn!(plugin = %id, reason, "installed tool server left unbound");
                registry.note_unbound(&id, reason);
            }
        }
    }
}

/// Installed Analysis plugins run as a `process` or a `wasm` module; both runtimes come later
/// (R4g, R4h), so they stay listed, unbound, with the reason.
fn note_unrunnable_analyses(registry: &mut PluginRegistry) {
    let waiting: Vec<_> = registry
        .manifests(PluginKind::Analysis)
        .filter(|manifest| !registry.is_bound(&manifest.id))
        .map(|manifest| (manifest.id.clone(), manifest.runtime))
        .collect();
    for (id, runtime) in waiting {
        let reason = format!("the {runtime:?} runtime for analysis plugins is not available yet");
        tracing::warn!(plugin = %id, reason, "installed analysis left unbound");
        registry.note_unbound(&id, reason);
    }
}

/// Built-ins first, then the installed manifests, without plugin directories (tests). The built-in
/// analyses are bound to standalone services.
#[cfg(test)]
pub(crate) fn build(
    forges: Option<Vec<Arc<dyn ForgePort>>>,
    installed: &[ReviewTabPluginFile],
) -> (PluginRegistry, Vec<PluginRefusal>) {
    let analyses = Some(crate::analysis_plugins::standalone_analyses());
    let (registry, refused, _) = build_in(
        forges,
        analyses,
        super::builtin_workspaces(),
        installed,
        None,
    );
    (registry, refused)
}

/// Like `build`, for a project at `root`: also returns each installed plugin's directory by id, so
/// an agent's relative program resolves there.
pub(super) fn build_in(
    forges: Option<Vec<Arc<dyn ForgePort>>>,
    analyses: Option<Vec<Arc<dyn AnalysisPort>>>,
    workspaces: Vec<Arc<dyn WorkspacePort>>,
    installed: &[ReviewTabPluginFile],
    root: Option<&Path>,
) -> (
    PluginRegistry,
    Vec<PluginRefusal>,
    BTreeMap<String, PathBuf>,
) {
    let (mut registry, mut refused) = builtin_registry_with(forges, analyses, workspaces);
    refused.extend(registry.load_installed(installed));
    let mut dirs = BTreeMap::new();
    for file in installed {
        let dir = root.and_then(|root| root.join(&file.path).parent().map(Path::to_path_buf));
        if let (Ok(manifest), Some(dir)) = (parse_installed_manifest(file), dir) {
            dirs.insert(manifest.id, dir);
        }
    }
    bind_installed_agents(&mut registry, &dirs);
    bind_installed_tools(&mut registry, &dirs);
    note_unrunnable_analyses(&mut registry);
    registry.bind_views();
    (registry, refused, dirs)
}
