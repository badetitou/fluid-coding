use serde::{Deserialize, Serialize};

use super::{PluginKind, PluginManifest, PluginRefusal, PluginRuntime};

/// Where a registered plugin comes from: shipped with fluid-coding, or installed in the project.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PluginSource {
    Builtin,
    Installed,
}

/// One listed plugin. `bound` is false when the registry holds the manifest but no implementation:
/// the plugin is valid and listed, but its port cannot execute it yet.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginEntry {
    pub manifest: PluginManifest,
    pub source: PluginSource,
    pub bound: bool,
    /// Why an unbound plugin could not be bound, when known (for example a Tools manifest without
    /// a command).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unbound_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortListing {
    pub kind: PluginKind,
    /// The runtimes this port accepts.
    pub runtimes: Vec<PluginRuntime>,
    pub plugins: Vec<PluginEntry>,
}

/// `GET /api/plugins`: the six ports and every plugin on them, plus the plugins that were refused.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistryView {
    pub ports: Vec<PortListing>,
    #[serde(default)]
    pub refused: Vec<PluginRefusal>,
}
