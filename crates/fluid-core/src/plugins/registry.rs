use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PluginKind {
    Agent,
    Language,
    Narrative,
    Editor,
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
}

impl PluginRegistry {
    pub fn register(&mut self, manifest: &PluginManifest) {
        let list = match manifest.kind {
            PluginKind::Agent => &mut self.agents,
            PluginKind::Language => &mut self.languages,
            PluginKind::Narrative => &mut self.narratives,
            PluginKind::Editor => &mut self.editors,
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_groups_ids_by_kind() {
        let mut registry = PluginRegistry::default();
        registry.register(&PluginManifest {
            id: "opencode".into(),
            label: "opencode".into(),
            kind: PluginKind::Agent,
            version: "0.1.0".into(),
            capabilities: vec!["run".into()],
            config: None,
        });
        registry.register(&PluginManifest {
            id: "typescript".into(),
            label: "TypeScript".into(),
            kind: PluginKind::Language,
            version: "0.1.0".into(),
            capabilities: vec!["symbols".into()],
            config: None,
        });
        assert_eq!(registry.ids(PluginKind::Agent), ["opencode"]);
        assert_eq!(registry.ids(PluginKind::Language), ["typescript"]);
    }
}
