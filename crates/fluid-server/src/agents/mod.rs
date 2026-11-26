//! Agent adapters behind the pure `fluid_core::AgentPort` seam.
//!
//! Adapters may start a local CLI, but they never write repository files: they return patch
//! proposals only. The edit plugin is the authority for applying patches and creating checkpoints.

mod cli;
mod configured;
mod fake;
mod fluid;

pub(crate) use configured::ConfiguredAgent;
pub(crate) use fake::FakeAgent;
pub(crate) use fluid::FluidAgent;

use std::path::{Path, PathBuf};

use fluid_core::{AgentPort, PluginManifest};

use crate::telemetry::{RunTelemetry, endpoint_port};

pub(crate) const FLUID_ID: &str = "fluid";
pub(crate) const FAKE_ID: &str = "fake";
pub(crate) const OPENCODE_ID: &str = "opencode";
pub(crate) const CLAUDE_CODE_ID: &str = "claude-code";

/// Serializable manifests advertised by `GET /api/agents/plugins`.
pub(crate) fn registry() -> Vec<PluginManifest> {
    vec![
        fluid::manifest(),
        FakeAgent.manifest(),
        configured_manifest(OPENCODE_ID, "opencode", "opencode CLI"),
        configured_manifest(CLAUDE_CODE_ID, "claude", "Claude Code CLI"),
    ]
}

/// Resolves a plugin id to an adapter. `fluid` follows General settings; direct CLI ids keep their
/// documented defaults so older callers and setup fixtures still work.
pub(crate) fn build(
    id: &str,
    settings_path: &Path,
    cwd: Option<PathBuf>,
) -> Option<Box<dyn AgentPort>> {
    match id {
        FLUID_ID => Some(Box::new(FluidAgent::new(settings_path, cwd))),
        FAKE_ID => Some(Box::new(FakeAgent)),
        OPENCODE_ID => configured(OPENCODE_ID, "opencode", "opencode CLI", settings_path, cwd),
        CLAUDE_CODE_ID => configured(
            CLAUDE_CODE_ID,
            "claude",
            "Claude Code CLI",
            settings_path,
            cwd,
        ),
        _ => None,
    }
}

fn configured(
    id: &str,
    provider_id: &str,
    label: &str,
    settings_path: &Path,
    cwd: Option<PathBuf>,
) -> Option<Box<dyn AgentPort>> {
    let command = crate::settings::model::PROVIDERS
        .iter()
        .find(|provider| provider.id == provider_id)?
        .default_command
        .to_string();
    let settings = crate::settings::read(settings_path);
    Some(Box::new(ConfiguredAgent::new(cli::CliConfig {
        plugin_id: id.to_string(),
        provider_id: provider_id.to_string(),
        label: label.to_string(),
        command,
        cwd,
        telemetry: RunTelemetry::new(&settings, endpoint_port(), id),
    })))
}

fn configured_manifest(id: &str, provider_id: &str, label: &str) -> PluginManifest {
    ConfiguredAgent::new(cli::CliConfig {
        plugin_id: id.to_string(),
        provider_id: provider_id.to_string(),
        label: label.to_string(),
        command: crate::settings::model::PROVIDERS
            .iter()
            .find(|provider| provider.id == provider_id)
            .map(|provider| provider.default_command.to_string())
            .unwrap_or_default(),
        cwd: None,
        telemetry: RunTelemetry::disabled(),
    })
    .manifest()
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
        assert_eq!(manifests.len(), 4);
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
        assert_eq!(manifests[0].id, FLUID_ID);
        assert_eq!(manifests[1].id, FAKE_ID);
        assert_eq!(manifests[1].runtime, PluginRuntime::Native);
        assert!(manifests[1].permissions.is_empty());
        for manifest in [&manifests[0], &manifests[2], &manifests[3]] {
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

    #[test]
    fn build_resolves_every_advertised_id() {
        let path = Path::new("/tmp/fluid-agent-build-settings.json");
        let ids = registry()
            .into_iter()
            .map(|manifest| manifest.id)
            .collect::<Vec<_>>();
        for id in ids {
            assert!(build(&id, path, None).is_some(), "missing adapter for {id}");
        }
        assert!(build("unknown", path, None).is_none());
    }
}
