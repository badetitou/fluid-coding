//! Wire types for first-run setup (ADR-0015). Every field mirrors `packages/contracts/src/setup.ts`.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{PluginManifest, ProjectError, TrustMode};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SetupSource {
    Deterministic,
    Llm,
    Mixed,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SetupTaskProvider {
    #[default]
    Local,
    Github,
    Gitlab,
}

/// How the first-run workspace root was found. Mirrors `workspaceSourceSchema` in contracts.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum WorkspaceSource {
    Env,
    CurrentDir,
    GitRoot,
    Manifest,
}

/// Filesystem facts observed before the user edits anything. Never derived from chat or LLM text.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedWorkspace {
    pub root: String,
    pub name: String,
    pub git_root: bool,
    pub configured: bool,
    pub source: WorkspaceSource,
    #[serde(default)]
    pub repo_paths: Vec<String>,
}

fn empty() -> String {
    String::new()
}

fn default_trust() -> TrustMode {
    TrustMode::Propose
}

fn default_true() -> bool {
    true
}

fn default_launch_path() -> String {
    "/".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupRepoInput {
    pub repo_key: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupGuidedInput {
    #[serde(default = "empty")]
    pub name: String,
    #[serde(default = "empty")]
    pub root: String,
    #[serde(default)]
    pub repos: Vec<SetupRepoInput>,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub plugins: Vec<String>,
    #[serde(default = "default_trust")]
    pub trust: TrustMode,
    #[serde(default)]
    pub task_provider: SetupTaskProvider,
}

impl Default for SetupGuidedInput {
    fn default() -> Self {
        Self {
            name: empty(),
            root: empty(),
            repos: Vec::new(),
            languages: Vec::new(),
            plugins: Vec::new(),
            trust: default_trust(),
            task_provider: SetupTaskProvider::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum SetupRequest {
    Chat {
        text: String,
        #[serde(default)]
        guided: Option<SetupGuidedInput>,
    },
    Guided {
        guided: SetupGuidedInput,
    },
}

impl SetupRequest {
    pub fn guided(&self) -> &SetupGuidedInput {
        static DEFAULT: SetupGuidedInput = SetupGuidedInput {
            name: String::new(),
            root: String::new(),
            repos: Vec::new(),
            languages: Vec::new(),
            plugins: Vec::new(),
            trust: TrustMode::Propose,
            task_provider: SetupTaskProvider::Local,
        };
        match self {
            Self::Guided { guided } => guided,
            Self::Chat { guided, .. } => guided.as_ref().unwrap_or(&DEFAULT),
        }
    }

    pub fn chat_text(&self) -> Option<&str> {
        match self {
            Self::Chat { text, .. } => Some(text),
            Self::Guided { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupProjectSummary {
    pub id: String,
    pub name: String,
    pub root: String,
    #[serde(default)]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub needs_setup: bool,
    /// True when the app was opened without an explicit workspace and must present the launcher.
    #[serde(default)]
    pub requires_project_selection: bool,
    #[serde(default)]
    pub projects: Vec<SetupProjectSummary>,
    #[serde(default)]
    pub available_plugins: Vec<PluginManifest>,
    #[serde(default)]
    pub llm_available: bool,
    /// Absent on older servers; `None` means no usable local project was detected.
    #[serde(default)]
    pub detected_workspace: Option<DetectedWorkspace>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupRepoProposal {
    pub repo_key: String,
    pub path: String,
    #[serde(default)]
    pub languages: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupPluginChoice {
    pub id: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "empty")]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupProject {
    pub name: String,
    pub root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupProposal {
    pub source: SetupSource,
    pub project: SetupProject,
    pub repos: Vec<SetupRepoProposal>,
    #[serde(default)]
    pub plugins: Vec<SetupPluginChoice>,
    #[serde(default = "default_trust")]
    pub trust: TrustMode,
    #[serde(default)]
    pub task_provider: SetupTaskProvider,
    #[serde(default)]
    pub questions: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupApplyRequest {
    pub proposal: SetupProposal,
    #[serde(default)]
    pub allow_permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupApplyResult {
    pub project_id: String,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default = "default_launch_path")]
    pub launch_path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatHints {
    pub name: String,
    pub root: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetupEnrichment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub reasons: std::collections::BTreeMap<String, String>,
}

/// Observations supplied by the filesystem adapter. Nothing here is trusted until validated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupFacts {
    pub root: String,
    pub checkouts: Vec<String>,
    pub files: Vec<String>,
    pub known_plugins: Vec<PluginManifest>,
    pub enrichment: Option<SetupEnrichment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupError {
    Blank(&'static str),
    InvalidPath { field: &'static str, value: String },
    Project(ProjectError),
    UnknownPlugin(String),
    PermissionDenied(Vec<String>),
    Io(String),
}

impl From<ProjectError> for SetupError {
    fn from(error: ProjectError) -> Self {
        Self::Project(error)
    }
}

impl fmt::Display for SetupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blank(field) => write!(formatter, "{field} must not be blank"),
            Self::InvalidPath { field, value } => {
                write!(formatter, "{field} `{value}` is not a safe local path")
            }
            Self::Project(error) => write!(formatter, "{error}"),
            Self::UnknownPlugin(id) => write!(formatter, "unknown plugin `{id}`"),
            Self::PermissionDenied(permissions) => write!(
                formatter,
                "allow these permissions before applying: {}",
                permissions.join(", ")
            ),
            Self::Io(message) => write!(formatter, "setup I/O error: {message}"),
        }
    }
}

impl std::error::Error for SetupError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_status_without_detection_still_parses() {
        let status: SetupStatus = serde_json::from_str(
            r#"{"needsSetup":true,"projects":[],"availablePlugins":[],"llmAvailable":false}"#,
        )
        .expect("legacy status");
        assert_eq!(status.detected_workspace, None);
        assert!(!status.requires_project_selection);
    }

    #[test]
    fn detected_workspace_uses_camel_case_on_the_wire() {
        let detected = DetectedWorkspace {
            root: "/dev/fluid".to_string(),
            name: "fluid".to_string(),
            git_root: true,
            configured: false,
            source: WorkspaceSource::GitRoot,
            repo_paths: vec![".".to_string()],
        };
        let json = serde_json::to_value(&detected).expect("serialize");
        assert_eq!(json["gitRoot"], true);
        assert_eq!(json["repoPaths"][0], ".");
        assert_eq!(json["source"], "gitRoot");
        let parsed: DetectedWorkspace = serde_json::from_value(json).expect("parse");
        assert_eq!(parsed, detected);
    }
}
