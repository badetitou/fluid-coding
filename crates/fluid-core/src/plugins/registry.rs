use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fmt, hash::Hash};

/// Current manifest contract version. Bump only with a deliberate contract proposal.
pub const CURRENT_CONTRACT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PluginKind {
    Agent,
    Language,
    Narrative,
    Editor,
    Forge,
}

/// Where the plugin code runs. `process` is the native tier's external-executable shape.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PluginRuntime {
    Web,
    Wasm,
    #[default]
    Native,
    Process,
}

/// Which side of the workbench hosts the plugin.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PluginHost {
    Web,
    #[default]
    Server,
    Both,
}

/// Explicit capabilities a plugin must request; nothing is granted implicitly.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum PluginPermission {
    #[serde(rename = "workspace:read")]
    WorkspaceRead,
    #[serde(rename = "workspace:write")]
    WorkspaceWrite,
    #[serde(rename = "tasks:read")]
    TasksRead,
    #[serde(rename = "network:out")]
    NetworkOut,
    #[serde(rename = "process:spawn")]
    ProcessSpawn,
    /// Read connected forge accounts and reviews. Read-only: no posting or approving.
    #[serde(rename = "forge:read")]
    ForgeRead,
    /// Declared-only capability for a future comment/approve adapter.
    #[serde(rename = "forge:write")]
    ForgeWrite,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub label: String,
    pub kind: PluginKind,
    pub version: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<serde_json::Value>,
    /// Additive metadata: older manifests deserialize with native built-in defaults.
    #[serde(default)]
    pub runtime: PluginRuntime,
    #[serde(default)]
    pub host: PluginHost,
    #[serde(default)]
    pub entry: String,
    #[serde(default)]
    pub permissions: Vec<PluginPermission>,
    #[serde(default)]
    pub slots: Vec<String>,
    #[serde(default = "current_contract_version")]
    pub contract_version: u32,
}

fn current_contract_version() -> u32 {
    CURRENT_CONTRACT_VERSION
}

fn unique<T: Eq + Hash>(items: &[T]) -> bool {
    let mut seen = HashSet::with_capacity(items.len());
    items.iter().all(|item| seen.insert(item))
}

impl PluginManifest {
    /// Manifest validation is independent of the port a plugin implements. Runtime is metadata:
    /// validating a manifest never grants a permission or changes port behaviour.
    pub fn validate(&self) -> Result<(), PluginError> {
        for (field, value) in [
            ("id", self.id.as_str()),
            ("label", self.label.as_str()),
            ("version", self.version.as_str()),
        ] {
            if value.trim().is_empty() {
                return Err(PluginError::new(
                    &self.id,
                    format!("{field} must not be blank"),
                ));
            }
        }
        if !self.entry.is_empty() && self.entry.trim().is_empty() {
            return Err(PluginError::new(&self.id, "entry must not be blank"));
        }
        if !unique(&self.permissions) {
            return Err(PluginError::new(
                &self.id,
                "permissions must not contain duplicates",
            ));
        }
        if !unique(&self.slots) {
            return Err(PluginError::new(
                &self.id,
                "slots must not contain duplicates",
            ));
        }
        if self.contract_version == 0 {
            return Err(PluginError::new(
                &self.id,
                "contractVersion must be positive",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginError {
    pub plugin: String,
    pub message: String,
}

impl PluginError {
    pub fn new(plugin: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            plugin: plugin.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for PluginError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.plugin, self.message)
    }
}

impl std::error::Error for PluginError {}

/// A tiny, dependency-free plugin registry. Plugins are registered by adapters at composition time;
/// the core only stores trait objects and never performs I/O itself.
#[derive(Default)]
pub struct PluginRegistry {
    agents: Vec<String>,
    languages: Vec<String>,
    narratives: Vec<String>,
    editors: Vec<String>,
    forges: Vec<String>,
}

impl PluginRegistry {
    /// Discovery path: validate before activation. Invalid plugins fail in isolation.
    pub fn try_register(&mut self, manifest: &PluginManifest) -> Result<(), PluginError> {
        manifest.validate()?;
        self.register(manifest);
        Ok(())
    }

    pub fn register(&mut self, manifest: &PluginManifest) {
        let list = match manifest.kind {
            PluginKind::Agent => &mut self.agents,
            PluginKind::Language => &mut self.languages,
            PluginKind::Narrative => &mut self.narratives,
            PluginKind::Editor => &mut self.editors,
            PluginKind::Forge => &mut self.forges,
        };
        if !list.contains(&manifest.id) {
            list.push(manifest.id.clone());
        }
    }

    pub fn ids(&self, kind: PluginKind) -> &[String] {
        match kind {
            PluginKind::Agent => &self.agents,
            PluginKind::Language => &self.languages,
            PluginKind::Narrative => &self.narratives,
            PluginKind::Editor => &self.editors,
            PluginKind::Forge => &self.forges,
        }
    }
}

#[cfg(test)]
mod tests {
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
        let manifest: PluginManifest = serde_json::from_str(
            r#"{"id":"fake","label":"Fake","kind":"agent","version":"0.1.0"}"#,
        )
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
}
