//! The `AgentPort` of an ACP agent manifest (ADR-0064): a built-in or an installed `process` agent.
//! The manifest carries the command; the process boundary lives in `acp`. The instance the
//! registry binds has the default run context; `resolve` builds one per run with the cwd, tool
//! servers and telemetry of that run.

use std::{future::Future, path::Path, pin::Pin, sync::Arc};

use fluid_core::{
    AgentPort, AgentProgress, AgentRequest, AgentResponse, PluginError, PluginManifest,
};

use super::acp::{self, AcpConfig};
use crate::telemetry::RunTelemetry;

#[derive(Debug, Clone)]
pub(crate) struct ConfiguredAgent {
    manifest: PluginManifest,
    config: AcpConfig,
}

/// The ACP command a manifest declares: `config.command`, else its `entry`. `None` when neither
/// names a command, so the agent stays listed but unbound.
pub(crate) fn manifest_command(manifest: &PluginManifest) -> Option<String> {
    let declared = manifest
        .config
        .as_ref()
        .and_then(|config| config.get("command"))
        .and_then(serde_json::Value::as_str);
    declared
        .or(Some(manifest.entry.as_str()))
        .map(str::trim)
        .filter(|command| !command.is_empty())
        .map(str::to_string)
}

/// An installed plugin's relative program (`./run.sh`) is relative to its own directory, never to
/// the run's cwd (a task worktree). A bare name (found on PATH) and an absolute path stay as they are.
pub(crate) fn in_plugin_dir(command: &str, plugin_dir: Option<&Path>) -> String {
    let mut words = command.split_whitespace();
    let (Some(program), Some(dir)) = (words.next(), plugin_dir) else {
        return command.to_string();
    };
    if !program.contains('/') || Path::new(program).is_absolute() {
        return command.to_string();
    }
    let resolved = dir.join(program).to_string_lossy().into_owned();
    std::iter::once(resolved)
        .chain(words.map(str::to_string))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Why a plugin stays unbound when its relative program is a symlink out of its directory.
pub(crate) const LINK_ESCAPES_PLUGIN_DIR: &str =
    "its command is a relative path that resolves, through a symlink, outside the plugin directory";

/// Whether the relative program of `command` (first word, with a `/`) resolves, once symlinks are
/// followed, outside `plugin_dir`. The lexical rule (`escapes_plugin_dir`, no `..`) does not see a
/// link; this one does. A program that does not exist yet is not a link: the spawn reports it.
/// One rule for agents, tools and process plugins.
pub(crate) fn escapes_through_link(command: &str, plugin_dir: Option<&Path>) -> bool {
    let (Some(program), Some(dir)) = (command.split_whitespace().next(), plugin_dir) else {
        return false;
    };
    if !program.contains('/') || Path::new(program).is_absolute() {
        return false;
    }
    match (dir.join(program).canonicalize(), dir.canonicalize()) {
        (Ok(real), Ok(base)) => !real.starts_with(base),
        _ => false,
    }
}

/// The provider whose saved command and model choice apply: `config.provider`, else the plugin id.
pub(crate) fn manifest_provider(manifest: &PluginManifest) -> String {
    manifest
        .config
        .as_ref()
        .and_then(|config| config.get("provider"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or(&manifest.id)
        .to_string()
}

impl ConfiguredAgent {
    pub(crate) fn new(manifest: PluginManifest, config: AcpConfig) -> Self {
        Self { manifest, config }
    }

    /// The agent with the default context: the manifest's command, no cwd, no tools, no telemetry.
    /// `plugin_dir` is where an installed plugin lives; its relative program resolves there.
    pub(crate) fn from_manifest(
        manifest: PluginManifest,
        plugin_dir: Option<&Path>,
    ) -> Option<Self> {
        let command = in_plugin_dir(&manifest_command(&manifest)?, plugin_dir);
        let config = AcpConfig {
            plugin_id: manifest.id.clone(),
            provider_id: manifest_provider(&manifest),
            label: manifest.label.clone(),
            command,
            model: None,
            cwd: None,
            telemetry: RunTelemetry::disabled(),
            run_key: None,
            tool_servers: Vec::new(),
            must_be_gated: false,
        };
        Some(Self::new(manifest, config))
    }
}

impl AgentPort for ConfiguredAgent {
    fn manifest(&self) -> PluginManifest {
        self.manifest.clone()
    }

    fn run<'a>(
        &'a self,
        request: &'a AgentRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        Box::pin(acp::run(request.clone(), self.config.clone(), None))
    }

    fn run_with_progress<'a>(
        &'a self,
        request: &'a AgentRequest,
        progress: Arc<dyn AgentProgress>,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        Box::pin(acp::run(
            request.clone(),
            self.config.clone(),
            Some(progress),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::{CURRENT_CONTRACT_VERSION, PluginHost, PluginKind, PluginRuntime};

    fn manifest(config: Option<serde_json::Value>, entry: &str) -> PluginManifest {
        PluginManifest {
            id: "extra".into(),
            label: "Extra".into(),
            kind: PluginKind::Agent,
            version: "1.0.0".into(),
            capabilities: Vec::new(),
            config,
            runtime: PluginRuntime::Process,
            host: PluginHost::Server,
            entry: entry.into(),
            permissions: Vec::new(),
            slots: Vec::new(),
            contract_version: CURRENT_CONTRACT_VERSION,
            consumes: Vec::new(),
            inspect: None,
        }
    }

    #[test]
    fn the_command_comes_from_the_config_then_the_entry() {
        let configured = manifest(
            Some(serde_json::json!({ "command": "extra acp --x" })),
            "bin",
        );
        assert_eq!(
            manifest_command(&configured).as_deref(),
            Some("extra acp --x")
        );
        assert_eq!(
            manifest_command(&manifest(None, "extra-acp")).as_deref(),
            Some("extra-acp")
        );
        assert_eq!(manifest_command(&manifest(None, "")), None);
        assert!(ConfiguredAgent::from_manifest(manifest(None, ""), None).is_none());
    }

    #[test]
    fn a_relative_program_resolves_in_the_plugin_directory_only() {
        let dir = Path::new("/work/.fluid/plugins/extra");
        assert_eq!(
            in_plugin_dir("./run.sh --acp", Some(dir)),
            "/work/.fluid/plugins/extra/./run.sh --acp"
        );
        assert_eq!(
            in_plugin_dir("bin/agent", Some(dir)),
            "/work/.fluid/plugins/extra/bin/agent"
        );
        assert_eq!(in_plugin_dir("extra-acp --x", Some(dir)), "extra-acp --x");
        assert_eq!(in_plugin_dir("/usr/bin/agent", Some(dir)), "/usr/bin/agent");
        assert_eq!(in_plugin_dir("./run.sh", None), "./run.sh");
    }

    #[test]
    fn the_provider_defaults_to_the_plugin_id() {
        assert_eq!(manifest_provider(&manifest(None, "x")), "extra");
        let config = Some(serde_json::json!({ "provider": "claude" }));
        assert_eq!(manifest_provider(&manifest(config, "x")), "claude");
    }

    #[test]
    fn the_bound_agent_keeps_the_manifest_it_was_built_from() {
        let declared = manifest(None, "extra-acp");
        let agent = ConfiguredAgent::from_manifest(declared.clone(), None).expect("agent");
        assert_eq!(agent.manifest(), declared);
    }
}
