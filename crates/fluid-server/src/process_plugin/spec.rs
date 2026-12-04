//! How a manifest says to start a process plugin: `config.command` (one program), `args`, `env`,
//! and the two limits. Validation is the Tools port's (`ToolServerConfig`): a relative program that
//! leaves the plugin directory, an empty command and a bad `env` key are refused the same way.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use fluid_core::{PluginKind, PluginManifest, ToolServerConfig};

use crate::process_path::resolve_program;

const DEFAULT_TIMEOUT_MS: u64 = 30_000;
const MIN_TIMEOUT_MS: u64 = 50;
const MAX_TIMEOUT_MS: u64 = 600_000;
const DEFAULT_MAX_OUTPUT: usize = 8 * 1024 * 1024;
const MIN_MAX_OUTPUT: usize = 1024;
const MAX_MAX_OUTPUT: usize = 64 * 1024 * 1024;

/// A process plugin, ready to be spawned once per call.
#[derive(Debug, Clone)]
pub(crate) struct ProcessSpec {
    pub(crate) id: String,
    /// The port, as the handshake names it: `analysis` or `forge`.
    pub(crate) kind: &'static str,
    pub(crate) program: PathBuf,
    pub(crate) args: Vec<String>,
    pub(crate) env: Vec<(String, String)>,
    /// The plugin's own directory: the working directory of every call.
    pub(crate) dir: Option<PathBuf>,
    pub(crate) timeout: Duration,
    pub(crate) max_output: usize,
}

/// The wire name of a port the process contract covers.
pub(crate) fn wire_kind(kind: PluginKind) -> Option<&'static str> {
    match kind {
        PluginKind::Analysis => Some("analysis"),
        PluginKind::Forge => Some("forge"),
        _ => None,
    }
}

fn limit(config: &serde_json::Value, key: &str) -> Option<u64> {
    config.get(key).and_then(serde_json::Value::as_u64)
}

impl ProcessSpec {
    /// `Err` is the reason the plugin stays listed, unbound. `plugin_dir` is where an installed
    /// plugin lives: a relative program resolves there and every call runs there.
    pub(crate) fn from_manifest(
        manifest: &PluginManifest,
        plugin_dir: Option<&Path>,
    ) -> Result<Self, String> {
        let kind = wire_kind(manifest.kind)
            .ok_or_else(|| "the process contract covers Analysis and Forge only".to_string())?;
        let server = ToolServerConfig::from_manifest(manifest).map_err(str::to_string)?;
        let config = manifest.config.clone().unwrap_or_default();
        let command = server.decl.program;
        let program = match plugin_dir {
            Some(dir) if command.contains('/') && !Path::new(&command).is_absolute() => {
                dir.join(&command)
            }
            _ if command.contains('/') => PathBuf::from(&command),
            _ => resolve_program(&command),
        };
        let timeout = limit(&config, "timeoutMs")
            .unwrap_or(DEFAULT_TIMEOUT_MS)
            .clamp(MIN_TIMEOUT_MS, MAX_TIMEOUT_MS);
        let max_output = limit(&config, "maxOutputBytes")
            .and_then(|bytes| usize::try_from(bytes).ok())
            .unwrap_or(DEFAULT_MAX_OUTPUT)
            .clamp(MIN_MAX_OUTPUT, MAX_MAX_OUTPUT);
        Ok(Self {
            id: manifest.id.clone(),
            kind,
            program,
            args: server.decl.args,
            env: server.decl.env,
            dir: plugin_dir.map(Path::to_path_buf),
            timeout: Duration::from_millis(timeout),
            max_output,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::{CURRENT_CONTRACT_VERSION, ESCAPES_PLUGIN_DIR, PluginHost, PluginRuntime};

    fn manifest(kind: PluginKind, config: serde_json::Value) -> PluginManifest {
        PluginManifest {
            id: "acme".into(),
            label: "Acme".into(),
            kind,
            version: "1.0.0".into(),
            capabilities: Vec::new(),
            config: Some(config),
            runtime: PluginRuntime::Process,
            host: PluginHost::Server,
            entry: String::new(),
            permissions: Vec::new(),
            slots: Vec::new(),
            contract_version: CURRENT_CONTRACT_VERSION,
        }
    }

    #[test]
    fn a_relative_program_resolves_in_the_plugin_directory() {
        let dir = Path::new("/p/.fluid/plugins/acme");
        let spec = ProcessSpec::from_manifest(
            &manifest(
                PluginKind::Analysis,
                serde_json::json!({ "command": "./run.sh", "args": ["--x"], "timeoutMs": 10 }),
            ),
            Some(dir),
        )
        .expect("spec");
        assert_eq!(spec.program, dir.join("./run.sh"));
        assert_eq!(spec.dir.as_deref(), Some(dir));
        assert_eq!(spec.args, ["--x"]);
        assert_eq!(spec.timeout, Duration::from_millis(MIN_TIMEOUT_MS));
        assert_eq!(spec.kind, "analysis");
    }

    #[test]
    fn a_program_that_leaves_the_directory_is_refused() {
        let refused = ProcessSpec::from_manifest(
            &manifest(
                PluginKind::Forge,
                serde_json::json!({ "command": "../../bin/x" }),
            ),
            Some(Path::new("/p")),
        )
        .expect_err("refused");
        assert_eq!(refused, ESCAPES_PLUGIN_DIR);
    }

    #[test]
    fn only_analysis_and_forge_have_the_contract() {
        assert!(
            ProcessSpec::from_manifest(
                &manifest(PluginKind::Agent, serde_json::json!({ "command": "x" })),
                None
            )
            .is_err()
        );
    }
}
