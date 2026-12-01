//! MCP servers a run declares in ACP `session/new`, besides fluid's own team bridge (ADR-0057).
//!
//! ACP carries the server list for every provider (opencode, Claude Code, Codex adapters), so this is
//! the one typed injection point: no user config (`~/.claude.json`, `~/.codex/config.toml`) and no
//! versioned repo file (`opencode.json`) is ever written. A `pharo` project declares the PLexus
//! server named `pharo`, from its validated `pharoConfig.command`; the tools and skills stay those
//! of the installed PLexus / pharo-agent release.

use std::path::PathBuf;

use fluid_core::{Project, ProjectKind, ProjectPharoConfig};

use crate::{AppState, error::ApiError, process_path::find_program};

/// Server name the agent sees, so tools show as `pharo_*` / `mcp__pharo__*` like the plugin's own.
pub(crate) const PHARO_SERVER_NAME: &str = "pharo";

/// One stdio MCP server for `session/new`; plain data, no ACP types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct McpServerSpec {
    pub(crate) name: String,
    pub(crate) command: PathBuf,
    pub(crate) args: Vec<String>,
    pub(crate) env: Vec<(String, String)>,
}

/// Why a project's live tool server cannot be declared. The run is refused with this message; it
/// never falls back to the static Tonel provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ToolServerError {
    EmptyCommand,
    NotFound { program: String },
}

impl std::fmt::Display for ToolServerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyCommand => write!(
                f,
                "pharo-live: the project's pharoConfig.command is empty; set the PLexus MCP command"
            ),
            Self::NotFound { program } => write!(
                f,
                "pharo-live: `{program}` (PLexus MCP command) is not on PATH; install it or change \
                 the project's pharoConfig.command"
            ),
        }
    }
}

impl std::error::Error for ToolServerError {}

/// The active project's servers, for a route about to build a run. A pharo project whose PLexus
/// command cannot start refuses the run with the typed message; it never runs without its tools.
pub(crate) async fn for_active_project(state: &AppState) -> Result<Vec<McpServerSpec>, ApiError> {
    let Some(project) = state.inner.projects.read().await.active() else {
        return Ok(Vec::new());
    };
    for_project(&project).map_err(|error| {
        tracing::warn!(%error, project = %project.id, "project MCP server unavailable");
        ApiError::bad_request(error.to_string())
    })
}

/// The servers a run in `project` declares. A local project declares none.
pub(crate) fn for_project(project: &Project) -> Result<Vec<McpServerSpec>, ToolServerError> {
    for_kind(project.kind, project.pharo_config.as_ref(), find_program)
}

/// Pure over the program lookup, so tests do not depend on the machine's PATH.
fn for_kind(
    kind: ProjectKind,
    config: Option<&ProjectPharoConfig>,
    find: impl Fn(&str) -> Option<PathBuf>,
) -> Result<Vec<McpServerSpec>, ToolServerError> {
    if !kind.is_pharo() {
        return Ok(Vec::new());
    }
    let default = ProjectPharoConfig::default();
    let config = config.unwrap_or(&default);
    let mut argv = config.command.iter().map(|part| part.trim().to_string());
    let program = argv
        .next()
        .filter(|program| !program.is_empty())
        .ok_or(ToolServerError::EmptyCommand)?;
    let command = find(&program).ok_or(ToolServerError::NotFound { program })?;
    Ok(vec![McpServerSpec {
        name: PHARO_SERVER_NAME.into(),
        command,
        args: argv.filter(|arg| !arg.is_empty()).collect(),
        env: Vec::new(),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(program: &str) -> Option<PathBuf> {
        Some(PathBuf::from(format!("/usr/local/bin/{program}")))
    }

    #[test]
    fn a_local_project_declares_no_server() {
        let servers = for_kind(ProjectKind::Local, None, |_| None).expect("no error");
        assert!(servers.is_empty());
    }

    #[test]
    fn a_pharo_project_declares_plexus_from_the_default_config() {
        let servers = for_kind(ProjectKind::Pharo, None, found).expect("declared");
        assert_eq!(
            servers,
            [McpServerSpec {
                name: "pharo".into(),
                command: PathBuf::from("/usr/local/bin/npx"),
                args: ["--yes", "@evref-bl/plexus", "mcp", "--project", "."]
                    .map(String::from)
                    .to_vec(),
                env: Vec::new(),
            }]
        );
    }

    #[test]
    fn the_configured_command_and_version_win() {
        let config = ProjectPharoConfig {
            command: [
                "npx",
                "--yes",
                "@evref-bl/plexus@2.1.0",
                "mcp",
                "--project",
                "img",
            ]
            .map(String::from)
            .to_vec(),
            ..ProjectPharoConfig::default()
        };
        let servers = for_kind(ProjectKind::Pharo, Some(&config), found).expect("declared");
        assert_eq!(servers[0].args[1], "@evref-bl/plexus@2.1.0");
        assert_eq!(servers[0].args[4], "img");
    }

    #[test]
    fn a_missing_program_is_a_typed_error_not_a_fallback() {
        let error = for_kind(ProjectKind::Pharo, None, |_| None).expect_err("refused");
        assert_eq!(
            error,
            ToolServerError::NotFound {
                program: "npx".into()
            }
        );
        assert!(error.to_string().starts_with("pharo-live:"), "{error}");
    }

    #[test]
    fn an_empty_command_is_refused() {
        let config = ProjectPharoConfig {
            command: vec![" ".into()],
            ..ProjectPharoConfig::default()
        };
        let error = for_kind(ProjectKind::Pharo, Some(&config), found).expect_err("refused");
        assert_eq!(error, ToolServerError::EmptyCommand);
    }
}
