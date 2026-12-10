//! The built-in agents (ADR-0064): opencode, Claude Code and Codex are ACP agents declared as
//! `process` manifests, the same shape an installed agent uses. `fake` is the native test double.

use std::sync::Arc;

use fluid_core::{
    AgentPort, CURRENT_CONTRACT_VERSION, PluginHost, PluginKind, PluginManifest, PluginPermission,
    PluginRuntime,
};

use super::{ConfiguredAgent, FakeAgent};
use crate::settings::model::{BUILTIN_AGENT_PROVIDERS, PROVIDERS};

fn display_name(agent_id: &str) -> &'static str {
    match agent_id {
        "opencode" => "opencode CLI",
        "claude-code" => "Claude Code CLI",
        _ => "Codex CLI",
    }
}

/// The manifest of a built-in ACP agent. `config.command` is the provider's default command; a
/// command saved in General settings overrides it when a run starts.
fn acp_manifest(agent_id: &str, provider_id: &str, command: &str) -> PluginManifest {
    PluginManifest {
        id: agent_id.to_string(),
        label: display_name(agent_id).to_string(),
        kind: PluginKind::Agent,
        version: "0.1.0".into(),
        capabilities: vec!["run".into(), "patch".into(), "configured-command".into()],
        config: Some(serde_json::json!({ "provider": provider_id, "command": command })),
        runtime: PluginRuntime::Process,
        host: PluginHost::Server,
        entry: command.split_whitespace().next().unwrap_or_default().into(),
        permissions: vec![PluginPermission::ProcessSpawn, PluginPermission::NetworkOut],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: None,
    }
}

/// The built-in agents the plugin registry binds at startup, in listing order.
pub(crate) fn builtin_agents() -> Vec<Arc<dyn AgentPort>> {
    let mut agents: Vec<Arc<dyn AgentPort>> = vec![Arc::new(FakeAgent)];
    for (agent_id, provider_id) in BUILTIN_AGENT_PROVIDERS {
        let Some(provider) = PROVIDERS.iter().find(|provider| provider.id == provider_id) else {
            tracing::error!(agent = agent_id, "built-in agent names an unknown provider");
            continue;
        };
        let manifest = acp_manifest(agent_id, provider_id, provider.default_command);
        if let Some(agent) = ConfiguredAgent::from_manifest(manifest, None) {
            agents.push(Arc::new(agent));
        }
    }
    agents
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_acp_agent_is_a_valid_process_manifest_with_its_default_command() {
        let manifests: Vec<_> = builtin_agents().iter().map(|a| a.manifest()).collect();
        let ids: Vec<&str> = manifests.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["fake", "opencode", "claude-code", "codex"]);
        for manifest in &manifests {
            manifest.validate().expect("valid manifest");
            assert_eq!(manifest.kind, PluginKind::Agent);
        }
        let codex = &manifests[3];
        assert_eq!(codex.runtime, PluginRuntime::Process);
        assert_eq!(
            codex.config.as_ref().expect("config")["command"],
            "codex-acp"
        );
        assert_eq!(codex.entry, "codex-acp");
        assert_eq!(manifests[0].runtime, PluginRuntime::Native);
    }
}
