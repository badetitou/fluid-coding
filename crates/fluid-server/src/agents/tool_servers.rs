//! MCP servers a run declares in ACP `session/new` (ADR-0057, ADR-0064).
//!
//! ACP carries the server list for every provider (opencode, Claude Code, Codex adapters), so this is
//! the one typed injection point: no user config (`~/.claude.json`, `~/.codex/config.toml`) and no
//! versioned repo file (`opencode.json`) is ever written. The servers are the Tools plugins bound in
//! the registry and enabled for the active project; nothing here looks at the project's kind.

use std::path::PathBuf;

use fluid_core::{
    PluginRegistry, Project, ToolServerDecl, ToolServerEntry, ToolServersView, ToolsError,
};

use crate::{AppState, error::ApiError, process_path::find_program};

/// One stdio MCP server for `session/new`; plain data, no ACP types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct McpServerSpec {
    pub(crate) name: String,
    pub(crate) command: PathBuf,
    pub(crate) args: Vec<String>,
    pub(crate) env: Vec<(String, String)>,
}

/// Why a project's tool server cannot be declared. The run is refused with this message; it never
/// runs without the tools the project's plugins declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ToolServerError {
    Declare(ToolsError),
    NotFound { plugin: String, program: String },
}

impl std::fmt::Display for ToolServerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Declare(error) => error.fmt(f),
            Self::NotFound { plugin, program } => write!(
                f,
                "tool server `{plugin}`: `{program}` is not on PATH; install it or change the \
                 command it is configured with"
            ),
        }
    }
}

impl std::error::Error for ToolServerError {}

/// The servers every enabled, bound Tools plugin declares for `project`, with the owning plugin id.
fn declared(
    registry: &PluginRegistry,
    project: &Project,
) -> Result<Vec<(String, ToolServerDecl)>, ToolServerError> {
    let mut out = Vec::new();
    for port in registry.tool_servers() {
        if let Some(decl) = port.declare(project).map_err(ToolServerError::Declare)? {
            out.push((port.manifest().id, decl));
        }
    }
    Ok(out)
}

/// Pure over the program lookup, so tests do not depend on the machine's PATH.
pub(crate) fn resolve(
    registry: &PluginRegistry,
    project: &Project,
    find: impl Fn(&str) -> Option<PathBuf>,
) -> Result<Vec<McpServerSpec>, ToolServerError> {
    declared(registry, project)?
        .into_iter()
        .map(|(plugin, decl)| {
            let command = find(&decl.program).ok_or(ToolServerError::NotFound {
                plugin,
                program: decl.program,
            })?;
            Ok(McpServerSpec {
                name: decl.name,
                command,
                args: decl.args,
                env: decl.env,
            })
        })
        .collect()
}

/// The active project's servers, for a route about to build a run. A server whose program cannot
/// start refuses the run with the typed message; the run never goes without its tools.
pub(crate) async fn for_active_project(state: &AppState) -> Result<Vec<McpServerSpec>, ApiError> {
    let Some(project) = state.inner.projects.read().await.active() else {
        return Ok(Vec::new());
    };
    let plugins = state.plugins().await;
    resolve(&plugins.registry, &project, find_program).map_err(|error| {
        tracing::warn!(%error, project = %project.id, "project MCP server unavailable");
        ApiError::bad_request(error.to_string())
    })
}

/// What the next run will declare, for Settings: the servers, or the refusal a run would get.
pub(crate) async fn view_for_active_project(state: &AppState) -> ToolServersView {
    let Some(project) = state.inner.projects.read().await.active() else {
        return ToolServersView::default();
    };
    let plugins = state.plugins().await;
    match declared(&plugins.registry, &project) {
        Err(error) => ToolServersView {
            servers: Vec::new(),
            refusal: Some(error.to_string()),
        },
        Ok(found) => {
            let refusal = resolve(&plugins.registry, &project, find_program)
                .err()
                .map(|error| error.to_string());
            let servers = found
                .into_iter()
                .map(|(plugin_id, decl)| ToolServerEntry {
                    plugin_id,
                    name: decl.name,
                    command: std::iter::once(decl.program)
                        .chain(decl.args)
                        .collect::<Vec<_>>()
                        .join(" "),
                })
                .collect();
            ToolServersView { servers, refusal }
        }
    }
}

#[cfg(test)]
mod tests;
