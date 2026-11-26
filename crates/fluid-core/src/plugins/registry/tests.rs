use super::*;
use crate::plugins::language_providers::builtin_language_plugins;

fn builtin() -> PluginManifest {
    PluginManifest {
        id: "opencode".into(),
        label: "opencode".into(),
        kind: PluginKind::Agent,
        version: "0.1.0".into(),
        capabilities: vec!["run".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: String::new(),
        permissions: Vec::new(),
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
    }
}

#[test]
fn registry_groups_ids_by_kind() {
    let mut registry = PluginRegistry::default();
    registry.register(&builtin());
    registry.register(&PluginManifest {
        id: "typescript".into(),
        kind: PluginKind::Language,
        label: "TypeScript".into(),
        ..builtin()
    });
    assert_eq!(registry.ids(PluginKind::Agent), ["opencode"]);
    assert_eq!(registry.ids(PluginKind::Language), ["typescript"]);
}

#[test]
fn older_manifests_default_to_native_builtin_metadata() {
    let manifest: PluginManifest =
        serde_json::from_str(r#"{"id":"fake","label":"Fake","kind":"agent","version":"0.1.0"}"#)
            .expect("deserialize");
    assert_eq!(
        (manifest.runtime, manifest.host, manifest.contract_version),
        (
            PluginRuntime::Native,
            PluginHost::Server,
            CURRENT_CONTRACT_VERSION
        )
    );
    assert_eq!(manifest.entry, "");
    assert!(manifest.permissions.is_empty() && manifest.slots.is_empty());
}

#[test]
fn invalid_runtime_host_and_permission_are_rejected() {
    for json in [
        r#"{"id":"x","label":"X","kind":"agent","version":"1","runtime":"electron"}"#,
        r#"{"id":"x","label":"X","kind":"agent","version":"1","host":"browser"}"#,
        r#"{"id":"x","label":"X","kind":"agent","version":"1","permissions":["files:all"]}"#,
    ] {
        assert!(
            serde_json::from_str::<PluginManifest>(json).is_err(),
            "{json}"
        );
    }
}

fn rejected(patch: impl FnOnce(&mut PluginManifest)) -> bool {
    let mut manifest = builtin();
    patch(&mut manifest);
    manifest.validate().is_err()
}

#[test]
fn validation_rejects_blank_fields_and_duplicate_lists() {
    assert!(builtin().validate().is_ok());
    assert!(rejected(|m| m.id = " ".into()));
    assert!(rejected(|m| m.label = " ".into()));
    assert!(rejected(|m| m.version = " ".into()));
    assert!(rejected(|m| m.entry = " ".into()));
    assert!(rejected(
        |m| m.permissions = vec![PluginPermission::WorkspaceRead; 2]
    ));
    assert!(rejected(|m| m.slots = vec!["task.card.badge".into(); 2]));
    assert!(rejected(|m| m.contract_version = 0));
    let mut registry = PluginRegistry::default();
    assert!(registry.try_register(&builtin()).is_ok());
    assert!(
        registry
            .try_register(&PluginManifest {
                id: " ".into(),
                ..builtin()
            })
            .is_err()
    );
    assert_eq!(registry.ids(PluginKind::Agent), ["opencode"]);
}

#[test]
fn forge_kind_is_registered_without_read_permission_leaking_to_other_kinds() {
    use super::super::forge::{ForgeKind, forge_manifest, forge_write_manifest};

    let mut registry = PluginRegistry::default();
    registry.register(&builtin());
    registry.register(&forge_manifest(ForgeKind::GitHub));
    assert_eq!(registry.ids(PluginKind::Forge), ["forge:github"]);
    assert_eq!(registry.ids(PluginKind::Agent), ["opencode"]);
    assert!(
        forge_write_manifest(ForgeKind::GitLab)
            .permissions
            .contains(&PluginPermission::ForgeWrite)
    );
}

#[test]
fn static_language_descriptors_declare_native_runtime() {
    for plugin in builtin_language_plugins() {
        let manifest = plugin.descriptor();
        assert_eq!(manifest.runtime, PluginRuntime::Native);
        assert_eq!(manifest.host, PluginHost::Server);
        assert_eq!(manifest.contract_version, CURRENT_CONTRACT_VERSION);
        assert!(manifest.permissions.is_empty());
        manifest.validate().expect("valid descriptor");
    }
}
