//! Pure project-kind declarations. No I/O: paths stay data and PLexus stays a command declaration.

use serde::{Deserialize, Serialize};

/// Default project (and file) passed to PLexus when a pharo project omits its config.
pub const DEFAULT_PHARO_PROJECT: &str = ".";
/// Default PLexus MCP command, matching `packages/contracts/src/project.ts`.
pub const DEFAULT_PHARO_COMMAND: [&str; 6] = [
    "npx",
    "--yes",
    "@evref-bl/plexus",
    "mcp",
    "--project",
    DEFAULT_PHARO_PROJECT,
];

fn default_pharo_command() -> Vec<String> {
    DEFAULT_PHARO_COMMAND
        .iter()
        .map(|part| (*part).into())
        .collect()
}

fn default_pharo_project() -> String {
    DEFAULT_PHARO_PROJECT.to_string()
}

/// Kind of a project. `local` is the serde default so manifests without `kind` keep working.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProjectKind {
    #[default]
    Local,
    Pharo,
}

impl ProjectKind {
    pub fn is_pharo(self) -> bool {
        self == Self::Pharo
    }

    /// The wire name, as a manifest's `enabledFor` lists it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Pharo => "pharo",
        }
    }
}

/// How a pharo project reaches its image. PLexus is deliberately the only declared path.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProjectPharoMode {
    #[default]
    Plexus,
}

/// Pure declaration of the PLexus connection. No process, network or image access lives here.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPharoConfig {
    pub mode: ProjectPharoMode,
    #[serde(default = "default_pharo_command")]
    pub command: Vec<String>,
    #[serde(default = "default_pharo_project")]
    pub project: String,
}

impl Default for ProjectPharoConfig {
    fn default() -> Self {
        Self {
            mode: ProjectPharoMode::Plexus,
            command: default_pharo_command(),
            project: default_pharo_project(),
        }
    }
}
