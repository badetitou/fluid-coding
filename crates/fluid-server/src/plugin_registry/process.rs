//! Binds installed `process` Analysis and Forge manifests to the generic adapters (ADR-0064 R4g).
//! A manifest the adapter cannot run stays listed, unbound, with the reason.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use fluid_core::{
    AnalysisPort, PluginKind, PluginManifest, PluginRegistry, PluginRuntime, PortHandle,
};

use super::bind::{leave_unbound, waiting};
use crate::{
    model_service::ModelService,
    process_plugin::{ProcessAnalysis, ProcessForge, ProcessSpec},
    wasm_plugin::{WasmAnalysis, WasmSpec},
};

/// One installed analysis, ready to be discovered on its own thread.
type Discovery = Box<dyn FnOnce() -> Result<Arc<dyn AnalysisPort>, String> + Send>;

/// How the runtime of an installed Analysis manifest finds its results: a `process` one runs once, a
/// `wasm` one is compiled and asked twice (R4h). `Err` is why it stays unbound.
fn discovery(
    manifest: PluginManifest,
    dir: Option<&Path>,
    model: Arc<ModelService>,
) -> Result<Discovery, String> {
    match manifest.runtime {
        PluginRuntime::Process => {
            let spec = ProcessSpec::from_manifest(&manifest, dir)?;
            Ok(Box::new(move || {
                let analysis = ProcessAnalysis::discover(manifest, spec, model)?;
                Ok(Arc::new(analysis) as Arc<dyn AnalysisPort>)
            }))
        }
        PluginRuntime::Wasm => {
            let spec = WasmSpec::from_manifest(&manifest, dir)?;
            Ok(Box::new(move || {
                let analysis = WasmAnalysis::discover(manifest, spec, model)?;
                Ok(Arc::new(analysis) as Arc<dyn AnalysisPort>)
            }))
        }
        other => Err(format!(
            "the {other:?} runtime for analysis plugins is not available"
        )),
    }
}

/// Installed Analysis plugins: a `process` or `wasm` one is bound when it answers its handshake and
/// lists its results (this starts or compiles it once).
pub(super) fn bind_installed_analyses(
    registry: &mut PluginRegistry,
    dirs: &BTreeMap<String, PathBuf>,
    model: Option<&Arc<ModelService>>,
) {
    let mut candidates = Vec::new();
    for manifest in waiting(registry, PluginKind::Analysis) {
        let id = manifest.id.clone();
        let Some(model) = model else {
            leave_unbound(registry, &id, "no Model is available to feed it");
            continue;
        };
        let dir = dirs.get(&id).map(PathBuf::as_path);
        match discovery(manifest, dir, model.clone()) {
            Ok(discover) => candidates.push((id, discover)),
            Err(reason) => leave_unbound(registry, &id, reason),
        }
    }
    // All plugins are asked at once, each under the same short discovery deadline, so N plugins that
    // hang delay the build by one deadline, not N.
    let discovered: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = candidates
            .into_iter()
            .map(|(id, discover)| (id, scope.spawn(discover)))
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
                if let Err(error) = registry.bind(&id, PortHandle::Analysis(analysis)) {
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
