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
    /// Takes the project's `Model` (and a change set) and returns typed data: Structure, impact.
    Analysis,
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
