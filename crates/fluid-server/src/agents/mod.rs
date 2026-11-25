//! Agent adapters behind the pure `fluid_core::AgentPort` seam.
//!
//! Adapters may start a local CLI, but they never write repository files: they return patch
//! proposals only. The edit plugin is the authority for applying patches and creating checkpoints.

mod cli;
mod fake;

pub(crate) use cli::{ClaudeCodeAgent, OpencodeAgent};
pub(crate) use fake::FakeAgent;

use fluid_core::{AgentPort, PluginManifest};

pub(crate) const FAKE_ID: &str = "fake";
pub(crate) const OPENCODE_ID: &str = "opencode";
pub(crate) const CLAUDE_CODE_ID: &str = "claude-code";

/// Serializable manifests advertised by `GET /api/agents/plugins`.
pub(crate) fn registry() -> Vec<PluginManifest> {
    vec![
        FakeAgent.manifest(),
        OpencodeAgent.manifest(),
        ClaudeCodeAgent.manifest(),
    ]
}

pub(crate) fn build(id: &str) -> Option<Box<dyn AgentPort>> {
    match id {
        FAKE_ID => Some(Box::new(FakeAgent)),
        OPENCODE_ID => Some(Box::new(OpencodeAgent)),
        CLAUDE_CODE_ID => Some(Box::new(ClaudeCodeAgent)),
        _ => None,
    }
}

/// Advisory text in `AgentResponse.messages`; it never grants write permission by itself.
pub(crate) fn checkpoint_notice() -> String {
    "checkpoint requested; the edit plugin enforces checkpoints".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::{PluginHost, PluginKind, PluginPermission, PluginRuntime};

    #[test]
    fn web_editor_manifest_round_trips_with_all_runtime_fields() {
        let manifest = PluginManifest {
            id: "acme-task-badges".into(),
            label: "ACME task badges".into(),
            kind: PluginKind::Editor,
            version: "0.1.0".into(),
            capabilities: vec!["render".into()],
            config: None,
            runtime: PluginRuntime::Web,
            host: PluginHost::Web,
            entry: "./dist/index.js".into(),
            permissions: vec![PluginPermission::TasksRead],
            slots: vec!["task.card.badge".into()],
            contract_version: 2,
        };
        manifest.validate().expect("valid manifest");
        let json = serde_json::to_string(&manifest).expect("serialize");
        for field in [
            "\"runtime\":\"web\"",
            "\"host\":\"web\"",
            "\"entry\":\"./dist/index.js\"",
            "\"permissions\":[\"tasks:read\"]",
            "\"slots\":[\"task.card.badge\"]",
            "\"contractVersion\":2",
        ] {
            assert!(json.contains(field), "missing {field} in {json}");
        }
        let decoded: PluginManifest = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(decoded, manifest);
    }

    #[test]
    fn advertised_manifests_round_trip_with_runtime_metadata() {
        let manifests = registry();
        assert_eq!(manifests.len(), 3);
        for manifest in &manifests {
            manifest.validate().expect("valid manifest");
            let json = serde_json::to_string(manifest).expect("serialize");
            assert!(json.contains("\"runtime\""), "{json}");
            assert!(json.contains("\"host\""), "{json}");
            assert!(json.contains("\"permissions\""), "{json}");
            assert!(json.contains("\"contractVersion\""), "{json}");
            let decoded: PluginManifest = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(&decoded, manifest);
        }
        assert_eq!(manifests[0].runtime, PluginRuntime::Native);
        assert!(manifests[0].permissions.is_empty());
        for manifest in &manifests[1..] {
            assert_eq!(
                (manifest.runtime, manifest.host),
                (PluginRuntime::Process, PluginHost::Server)
            );
            assert_eq!(
                manifest.permissions,
                vec![PluginPermission::ProcessSpawn, PluginPermission::NetworkOut]
            );
            assert!(!manifest.entry.trim().is_empty() && manifest.slots.is_empty());
        }
    }
}
