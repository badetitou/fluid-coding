//! Helpers every binding step of the registry build shares: which manifests of a port still wait
//! for an implementation, and how one is left listed, unbound, with its reason.

use fluid_core::{PluginKind, PluginManifest, PluginRegistry, PluginRuntime};

/// The manifests of `kind` that have no implementation bound yet.
pub(super) fn waiting(registry: &PluginRegistry, kind: PluginKind) -> Vec<PluginManifest> {
    registry
        .manifests(kind)
        .filter(|manifest| !registry.is_bound(&manifest.id))
        .cloned()
        .collect()
}

/// Like `waiting`, for the `process` runtime only.
pub(super) fn waiting_processes(
    registry: &PluginRegistry,
    kind: PluginKind,
) -> Vec<PluginManifest> {
    let mut manifests = waiting(registry, kind);
    manifests.retain(|manifest| manifest.runtime == PluginRuntime::Process);
    manifests
}

/// Leaves `id` listed with `bound: false` and `reason`, and logs it.
pub(super) fn leave_unbound(registry: &mut PluginRegistry, id: &str, reason: impl Into<String>) {
    let reason = reason.into();
    tracing::warn!(plugin = id, reason, "installed plugin left unbound");
    registry.note_unbound(id, reason);
}
