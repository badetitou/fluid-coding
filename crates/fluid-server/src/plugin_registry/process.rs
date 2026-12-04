//! Binds installed `process` Analysis and Forge manifests to the generic adapters (ADR-0064 R4g).
//! A manifest the adapter cannot run stays listed, unbound, with the reason.

use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use fluid_core::{PluginKind, PluginManifest, PluginRegistry, PluginRuntime, PortHandle};

use crate::{
    model_service::ModelService,
    process_plugin::{ProcessAnalysis, ProcessForge, ProcessSpec},
};

/// Installed manifests of `kind` that are not bound yet, with their `process` runtime or not.
fn waiting(registry: &PluginRegistry, kind: PluginKind) -> Vec<PluginManifest> {
    registry
        .manifests(kind)
        .filter(|manifest| !registry.is_bound(&manifest.id))
        .cloned()
        .collect()
}

fn leave_unbound(registry: &mut PluginRegistry, id: &str, reason: String) {
    tracing::warn!(plugin = id, reason, "installed plugin left unbound");
    registry.note_unbound(id, reason);
}

/// Installed Analysis plugins: a `process` one is bound when it starts and lists its results
/// (this runs it once); a `wasm` one waits for R4h.
pub(super) fn bind_installed_analyses(
    registry: &mut PluginRegistry,
    dirs: &BTreeMap<String, PathBuf>,
    model: Option<&Arc<ModelService>>,
) {
    let mut candidates = Vec::new();
    for manifest in waiting(registry, PluginKind::Analysis) {
        let id = manifest.id.clone();
        if manifest.runtime != PluginRuntime::Process {
            let reason = format!(
                "the {:?} runtime for analysis plugins is not available yet",
                manifest.runtime
            );
            leave_unbound(registry, &id, reason);
            continue;
        }
        let Some(model) = model else {
            leave_unbound(registry, &id, "no Model is available to feed it".into());
            continue;
        };
        let dir = dirs.get(&id).map(PathBuf::as_path);
        match ProcessSpec::from_manifest(&manifest, dir) {
            Ok(spec) => candidates.push((manifest, spec, model.clone())),
            Err(reason) => leave_unbound(registry, &id, reason),
        }
    }
    // All plugins are asked at once, each under the same short discovery deadline, so N plugins that
    // hang delay the build by one deadline, not N.
    let discovered: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = candidates
            .into_iter()
            .map(|(manifest, spec, model)| {
                let id = manifest.id.clone();
                let handle = scope.spawn(move || ProcessAnalysis::discover(manifest, spec, model));
                (id, handle)
            })
            .collect();
        handles
            .into_iter()
            .map(|(id, handle)| {
                let found = handle
                    .join()
                    .unwrap_or_else(|_| Err("its discovery stopped".into()));
                (id, found)
            })
            .collect()
    });
    for (id, found) in discovered {
        match found {
            Ok(analysis) => {
                if let Err(error) = registry.bind(&id, PortHandle::Analysis(Arc::new(analysis))) {
                    tracing::error!(plugin = %id, %error, "installed analysis could not be bound");
                }
            }
            Err(reason) => leave_unbound(registry, &id, reason),
        }
    }
}

/// Installed `process` Forge plugins: bound when the manifest names its provider and its command.
pub(super) fn bind_installed_forges(
    registry: &mut PluginRegistry,
    dirs: &BTreeMap<String, PathBuf>,
) {
    for manifest in waiting(registry, PluginKind::Forge) {
        let id = manifest.id.clone();
        if manifest.runtime != PluginRuntime::Process {
            let reason = format!(
                "the {:?} runtime for forge plugins is not available",
                manifest.runtime
            );
            leave_unbound(registry, &id, reason);
            continue;
        }
        let dir = dirs.get(&id).map(PathBuf::as_path);
        let bound = ProcessSpec::from_manifest(&manifest, dir)
            .and_then(|spec| ProcessForge::from_manifest(manifest, spec));
        match bound {
            Ok(forge) => {
                if let Err(error) = registry.bind(&id, PortHandle::Forge(Arc::new(forge))) {
                    tracing::error!(plugin = %id, %error, "installed forge could not be bound");
                }
            }
            Err(reason) => leave_unbound(registry, &id, reason),
        }
    }
}
