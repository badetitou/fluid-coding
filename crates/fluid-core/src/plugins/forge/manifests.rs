//! The forge plugins' manifests.

use super::types::ForgeKind;
use crate::plugins::{
    CURRENT_CONTRACT_VERSION, PluginHost, PluginKind, PluginManifest, PluginPermission,
    PluginRuntime,
};

/// Read-only manifest. A plain `github.com` / `gitlab.com` account needs no base URL.
pub fn forge_manifest(kind: ForgeKind) -> PluginManifest {
    PluginManifest {
        id: format!("forge:{}", kind.slug()),
        label: match kind {
            ForgeKind::GitHub => "GitHub".into(),
            ForgeKind::GitLab => "GitLab".into(),
        },
        kind: PluginKind::Forge,
        version: "0.1.0".into(),
        capabilities: vec!["reviews:read".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: String::new(),
        permissions: vec![PluginPermission::NetworkOut, PluginPermission::ForgeRead],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: None,
    }
}

/// Declared-only manifest for the future comment/approve capability. No adapter implements it yet.
pub fn forge_write_manifest(kind: ForgeKind) -> PluginManifest {
    let mut manifest = forge_manifest(kind);
    manifest.id = format!("forge:{}:write", kind.slug());
    manifest.label = format!("{} (write)", manifest.label);
    manifest.capabilities = vec!["reviews:write".into()];
    manifest.permissions = vec![
        PluginPermission::NetworkOut,
        PluginPermission::ForgeRead,
        PluginPermission::ForgeWrite,
    ];
    manifest
}
