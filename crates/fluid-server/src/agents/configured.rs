//! A direct `AgentPort` adapter for a command from General settings. The process boundary lives in
//! `acp`; this module only supplies the plugin contract.

use std::{future::Future, pin::Pin, sync::Arc};

use fluid_core::{
    AgentPort, AgentProgress, AgentRequest, AgentResponse, CURRENT_CONTRACT_VERSION, PluginError,
    PluginHost, PluginKind, PluginManifest, PluginPermission, PluginRuntime,
};

use super::acp::{self, AcpConfig};

#[derive(Debug, Clone)]
pub(crate) struct ConfiguredAgent(AcpConfig);

impl ConfiguredAgent {
    pub(crate) fn new(config: AcpConfig) -> Self {
        Self(config)
    }
}

impl AgentPort for ConfiguredAgent {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: self.0.plugin_id.clone(),
            label: self.0.label.clone(),
            kind: PluginKind::Agent,
            version: "0.1.0".into(),
            capabilities: vec!["run".into(), "patch".into(), "configured-command".into()],
            config: Some(serde_json::json!({
                "provider": self.0.provider_id,
                "command": self.0.command,
            })),
            runtime: PluginRuntime::Process,
            host: PluginHost::Server,
            entry: self.0.program().to_string(),
            permissions: vec![PluginPermission::ProcessSpawn, PluginPermission::NetworkOut],
            slots: Vec::new(),
            contract_version: CURRENT_CONTRACT_VERSION,
        }
    }

    fn run<'a>(
        &'a self,
        request: &'a AgentRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        Box::pin(acp::run(request.clone(), self.0.clone(), None))
    }

    fn run_with_progress<'a>(
        &'a self,
        request: &'a AgentRequest,
        progress: Arc<dyn AgentProgress>,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        Box::pin(acp::run(request.clone(), self.0.clone(), Some(progress)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_advertises_the_configured_command() {
        let agent = ConfiguredAgent::new(AcpConfig {
            plugin_id: "opencode".into(),
            provider_id: "opencode".into(),
            label: "opencode".into(),
            command: "opencode acp".into(),
            model: None,
            cwd: None,
            telemetry: crate::telemetry::RunTelemetry::disabled(),
            run_key: None,
            team_lead: None,
            tool_servers: Vec::new(),
        });
        let manifest = agent.manifest();
        manifest.validate().expect("valid manifest");
        assert_eq!(manifest.id, "opencode");
        assert_eq!(manifest.entry, "opencode");
        assert_eq!(manifest.runtime, PluginRuntime::Process);
        assert_eq!(manifest.config.expect("config")["command"], "opencode acp");
    }
}
