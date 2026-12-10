//! The `ToolsPort` implementations (ADR-0064): a tool server is a manifest, not code. A built-in
//! and an installed `process` plugin share one shape (`ConfiguredTools`); the built-in `pharo`
//! plugin takes its command from the project's `pharoConfig.command` instead of its own config.

use std::{path::Path, sync::Arc};

use fluid_core::{
    CURRENT_CONTRACT_VERSION, PluginHost, PluginKind, PluginManifest, PluginPermission,
    PluginRuntime, Project, ProjectPharoConfig, ToolServerConfig, ToolServerDecl, ToolsError,
    ToolsPort,
};

use super::configured::{LINK_ESCAPES_PLUGIN_DIR, escapes_through_link, in_plugin_dir};

/// Id of the built-in PLexus plugin; also the server name, so tools show as `mcp__pharo__*`.
pub(crate) const PHARO_ID: &str = "pharo";

/// A Tools plugin whose manifest `config` carries the whole server.
pub(crate) struct ConfiguredTools {
    manifest: PluginManifest,
    config: ToolServerConfig,
}

impl ConfiguredTools {
    /// `plugin_dir` is where an installed plugin lives; a relative program resolves there, never
    /// against a run's cwd. `Err` carries the reason the plugin stays listed, unbound.
    pub(crate) fn from_manifest(
        manifest: PluginManifest,
        plugin_dir: Option<&Path>,
    ) -> Result<Self, &'static str> {
        let mut config = ToolServerConfig::from_manifest(&manifest)?;
        if escapes_through_link(&config.decl.program, plugin_dir) {
            return Err(LINK_ESCAPES_PLUGIN_DIR);
        }
        config.decl.program = in_plugin_dir(&config.decl.program, plugin_dir);
        Ok(Self { manifest, config })
    }
}

impl ToolsPort for ConfiguredTools {
    fn manifest(&self) -> PluginManifest {
        self.manifest.clone()
    }

    fn declare(&self, project: &Project) -> Result<Option<ToolServerDecl>, ToolsError> {
        Ok(self
            .config
            .enabled_for(project.kind)
            .then(|| self.config.decl.clone()))
    }
}

/// PLexus, for pharo-kind projects: the live Pharo image tools (ADR-0057).
pub(crate) struct PharoTools;

pub(crate) fn pharo_manifest() -> PluginManifest {
    PluginManifest {
        id: PHARO_ID.into(),
        label: "Pharo (PLexus)".into(),
        kind: PluginKind::Tools,
        version: "0.1.0".into(),
        capabilities: vec!["mcp".into(), "project-command".into()],
        // No `command`: it is the project's `pharoConfig.command`, validated when the project is saved.
        config: Some(serde_json::json!({ "name": PHARO_ID, "enabledFor": ["pharo"] })),
        runtime: PluginRuntime::Process,
        host: PluginHost::Server,
        entry: String::new(),
        permissions: vec![PluginPermission::ProcessSpawn],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: None,
    }
}

impl ToolsPort for PharoTools {
    fn manifest(&self) -> PluginManifest {
        pharo_manifest()
    }

    fn declare(&self, project: &Project) -> Result<Option<ToolServerDecl>, ToolsError> {
        if !project.kind.is_pharo() {
            return Ok(None);
        }
        let default = ProjectPharoConfig::default();
        let config = project.pharo_config.as_ref().unwrap_or(&default);
        let mut argv = config.command.iter().map(|part| part.trim().to_string());
        let program = argv
            .next()
            .filter(|program| !program.is_empty())
            .ok_or_else(|| ToolsError::EmptyCommand {
                plugin: PHARO_ID.into(),
            })?;
        Ok(Some(ToolServerDecl {
            name: PHARO_ID.into(),
            program,
            args: argv.filter(|arg| !arg.is_empty()).collect(),
            env: Vec::new(),
        }))
    }
}

/// The built-in Tools plugins the registry binds at startup, in listing order.
pub(crate) fn builtin_tools() -> Vec<Arc<dyn ToolsPort>> {
    vec![Arc::new(PharoTools)]
}
