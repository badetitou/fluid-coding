//! The Tools port (ADR-0064): MCP stdio tool servers declared to every agent session (ADR-0057).
//! A tool server is configuration, not code: a `process` manifest whose `config` names the command.
//! This module is pure; resolving the program on PATH and passing it to ACP live in the server.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::PluginManifest;
use crate::{Project, ProjectKind};

/// One stdio MCP server as a manifest declares it. `program` is not resolved yet: it may be a bare
/// name for PATH, an absolute path, or relative to the plugin directory.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolServerDecl {
    /// Server name the agent sees (tools show as `mcp__<name>__*`).
    pub name: String,
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// One server the next run will declare, as Settings lists it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolServerEntry {
    pub plugin_id: String,
    pub name: String,
    /// The program and its arguments, as declared (not resolved on PATH).
    pub command: String,
}

/// `GET /api/tool-servers`: what a run in the active project declares, and the refusal it would get
/// if a server cannot start.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolServersView {
    pub servers: Vec<ToolServerEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
}

/// Why a bound Tools plugin cannot declare its server for a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolsError {
    /// The command the plugin takes from the project is empty.
    EmptyCommand { plugin: String },
}

impl std::fmt::Display for ToolsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyCommand { plugin } => write!(
                f,
                "tool server `{plugin}`: its command is empty; set it in the project settings"
            ),
        }
    }
}

impl std::error::Error for ToolsError {}

/// The implementation a Tools plugin is bound to.
pub trait ToolsPort: Send + Sync {
    fn manifest(&self) -> PluginManifest;

    /// The server a run in `project` declares, `None` when the plugin is not enabled there.
    fn declare(&self, project: &Project) -> Result<Option<ToolServerDecl>, ToolsError>;
}

/// Why a manifest cannot become a bound tool server (shown as `unboundReason`).
pub const NO_COMMAND: &str =
    "its config has no `command` (one program; put its arguments in `args`)";
pub const ESCAPES_PLUGIN_DIR: &str =
    "its command is a relative path that leaves the plugin directory (no `..` components)";
pub const BAD_ENV: &str =
    "its `env` has an empty or `=`-containing key, or a value that is not a string";

/// Whether an installed plugin's program is a relative path with a `..` component, so it would
/// resolve outside `.fluid/plugins/<id>/`. A bare name (PATH lookup) and an absolute path are not
/// relative paths. `program` is the first word of a command.
pub fn escapes_plugin_dir(program: &str) -> bool {
    let program = program.split_whitespace().next().unwrap_or_default();
    program.contains('/')
        && !program.starts_with('/')
        && program.split('/').any(|part| part == "..")
}

/// The MCP server a manifest's `config` carries: `{ "name"?, "command", "args"?, "env"?,
/// "enabledFor"? }`. `enabledFor` lists project kinds; absent or empty means every project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolServerConfig {
    pub decl: ToolServerDecl,
    pub enabled_for: Vec<String>,
}

impl ToolServerConfig {
    /// `Err` carries the reason a manifest is not a usable server, so its plugin stays listed,
    /// unbound, with that reason.
    pub fn from_manifest(manifest: &PluginManifest) -> Result<Self, &'static str> {
        let config = manifest.config.as_ref().ok_or(NO_COMMAND)?;
        let program = config
            .get("command")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|program| !program.is_empty() && !program.contains(char::is_whitespace))
            .ok_or(NO_COMMAND)?;
        if escapes_plugin_dir(program) {
            return Err(ESCAPES_PLUGIN_DIR);
        }
        if let Some(object) = config.get("env").and_then(serde_json::Value::as_object) {
            let valid = |(key, value): (&String, &serde_json::Value)| {
                !key.is_empty() && !key.contains('=') && value.is_string()
            };
            if !object.iter().all(valid) {
                return Err(BAD_ENV);
            }
        }
        let strings = |key: &str| -> Vec<String> {
            config
                .get(key)
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        };
        let env: BTreeMap<String, String> = config
            .get("env")
            .and_then(serde_json::Value::as_object)
            .map(|object| {
                object
                    .iter()
                    .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let name = config
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&manifest.id);
        Ok(Self {
            decl: ToolServerDecl {
                name: name.to_string(),
                program: program.to_string(),
                args: strings("args"),
                env: env.into_iter().collect(),
            },
            enabled_for: strings("enabledFor"),
        })
    }

    pub fn enabled_for(&self, kind: ProjectKind) -> bool {
        self.enabled_for.is_empty() || self.enabled_for.iter().any(|item| item == kind.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PluginKind, PluginRuntime};

    fn manifest(config: serde_json::Value) -> PluginManifest {
        PluginManifest {
            id: "docs".into(),
            label: "Docs".into(),
            kind: PluginKind::Tools,
            version: "1.0.0".into(),
            capabilities: Vec::new(),
            config: Some(config),
            runtime: PluginRuntime::Process,
            host: Default::default(),
            entry: String::new(),
            permissions: Vec::new(),
            slots: Vec::new(),
            contract_version: 1,
            consumes: Vec::new(),
            inspect: None,
        }
    }

    #[test]
    fn a_command_with_args_env_and_kinds_is_read() {
        let config = ToolServerConfig::from_manifest(&manifest(serde_json::json!({
            "name": "docs-server", "command": "./serve", "args": ["--stdio"],
            "env": { "TOKEN": "x" }, "enabledFor": ["pharo"]
        })))
        .expect("config");
        assert_eq!(config.decl.name, "docs-server");
        assert_eq!(config.decl.program, "./serve");
        assert_eq!(config.decl.args, ["--stdio"]);
        assert_eq!(config.decl.env, [("TOKEN".to_string(), "x".to_string())]);
        assert!(config.enabled_for(ProjectKind::Pharo));
        assert!(!config.enabled_for(ProjectKind::Local));
    }

    #[test]
    fn the_name_defaults_to_the_plugin_id_and_no_kinds_means_every_project() {
        let config =
            ToolServerConfig::from_manifest(&manifest(serde_json::json!({ "command": "docs" })))
                .expect("config");
        assert_eq!(config.decl.name, "docs");
        assert!(config.enabled_for(ProjectKind::Local));
    }

    #[test]
    fn no_command_or_a_command_line_is_not_a_server() {
        for config in [
            serde_json::json!({}),
            serde_json::json!({ "command": " " }),
            serde_json::json!({ "command": "npx --yes docs" }),
            serde_json::json!({ "command": 3 }),
        ] {
            assert_eq!(
                ToolServerConfig::from_manifest(&manifest(config)),
                Err(NO_COMMAND)
            );
        }
    }

    #[test]
    fn a_relative_command_leaving_the_plugin_directory_is_refused() {
        for command in ["../evil", "./a/../../evil", "bin/../../x", "a/.."] {
            let config = serde_json::json!({ "command": command });
            assert_eq!(
                ToolServerConfig::from_manifest(&manifest(config)),
                Err(ESCAPES_PLUGIN_DIR),
                "{command}"
            );
        }
        for command in ["./serve", "bin/serve", "/usr/bin/x", "docs-mcp", "a..b/c"] {
            let config = serde_json::json!({ "command": command });
            assert!(
                ToolServerConfig::from_manifest(&manifest(config)).is_ok(),
                "{command}"
            );
        }
    }

    #[test]
    fn env_keys_must_be_names_and_values_strings() {
        for env in [
            serde_json::json!({ "": "x" }),
            serde_json::json!({ "A=B": "x" }),
            serde_json::json!({ "A": 1 }),
        ] {
            let config = serde_json::json!({ "command": "docs", "env": env });
            assert_eq!(
                ToolServerConfig::from_manifest(&manifest(config)),
                Err(BAD_ENV)
            );
        }
    }
}
