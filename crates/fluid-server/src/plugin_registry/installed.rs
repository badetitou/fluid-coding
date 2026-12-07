//! Installed plugins: their manifests register next to the built-ins, then the ones whose port has a
//! command-based implementation (Agent, Tools) are bound, with each plugin's directory by id.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use fluid_core::{
    AnalysisPort, ESCAPES_PLUGIN_DIR, ForgePort, PluginKind, PluginRefusal, PluginRegistry,
    PortHandle, ReviewTabPluginFile, WorkspacePort, builtin_views_reading, escapes_plugin_dir,
    is_required_builtin, parse_installed_manifest,
};

use super::{
    bind::{leave_unbound, waiting_processes},
    builtin_registry_with,
    process::{bind_installed_analyses, bind_installed_forges},
};
use crate::{agents, model_service::ModelService};

/// Binds every installed agent that declares an ACP command to the same adapter the built-ins use.
/// One without a command stays listed, unbound.
pub(super) fn bind_installed_agents(
    registry: &mut PluginRegistry,
    plugin_dirs: &BTreeMap<String, PathBuf>,
) {
    for manifest in waiting_processes(registry, PluginKind::Agent) {
        let id = manifest.id.clone();
        let dir = plugin_dirs.get(&id).map(PathBuf::as_path);
        let command = agents::manifest_command(&manifest);
        if command.as_deref().is_some_and(escapes_plugin_dir) {
            leave_unbound(registry, &id, ESCAPES_PLUGIN_DIR);
            continue;
        }
        if command
            .as_deref()
            .is_some_and(|command| agents::escapes_through_link(command, dir))
        {
            leave_unbound(registry, &id, agents::LINK_ESCAPES_PLUGIN_DIR);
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
    for manifest in waiting_processes(registry, PluginKind::Tools) {
        let id = manifest.id.clone();
        let dir = plugin_dirs.get(&id).map(PathBuf::as_path);
        match agents::ConfiguredTools::from_manifest(manifest, dir) {
            Ok(tools) => {
                if let Err(error) = registry.bind(&id, PortHandle::Tools(Arc::new(tools))) {
                    tracing::error!(plugin = %id, %error, "installed tool server could not be bound");
                }
            }
            Err(reason) => leave_unbound(registry, &id, reason),
        }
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
        &BTreeSet::new(),
        installed,
        None,
        None,
    );
    (registry, refused)
}

/// Like `build`, for a project at `root`: also returns each installed plugin's directory by id, so
/// an agent's relative program resolves there. `model` feeds the installed process analyses; without
/// it they stay unbound.
pub(super) fn build_in(
    forges: Option<Vec<Arc<dyn ForgePort>>>,
    analyses: Option<Vec<Arc<dyn AnalysisPort>>>,
    workspaces: Vec<Arc<dyn WorkspacePort>>,
    disabled: &BTreeSet<String>,
    installed: &[ReviewTabPluginFile],
    root: Option<&Path>,
    model: Option<&Arc<ModelService>>,
) -> (
    PluginRegistry,
    Vec<PluginRefusal>,
    BTreeMap<String, PathBuf>,
) {
    let (mut registry, mut refused) = builtin_registry_with(forges, analyses, workspaces);
    // A switched-off built-in is not registered, so nothing looks it up; the Workspace port stays.
    for id in disabled {
        let required = registry
            .manifest(id)
            .is_some_and(|manifest| is_required_builtin(manifest.kind));
        if !required && registry.remove_builtin(id) {
            tracing::info!(plugin = %id, "built-in plugin switched off by the project");
            refused.retain(|refusal| refusal.path != format!("builtin:{id}"));
            // Its built-in review tabs go with it.
            for view in builtin_views_reading(id) {
                registry.remove_builtin(&view);
            }
        }
    }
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
    bind_installed_analyses(&mut registry, &dirs, model);
    bind_installed_forges(&mut registry, &dirs);
    registry.bind_views();
    (registry, refused, dirs)
}
