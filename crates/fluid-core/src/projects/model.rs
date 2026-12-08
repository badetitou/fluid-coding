use serde::{Deserialize, Serialize};

use super::kind::{ProjectKind, ProjectPharoConfig};
use crate::{ai_review::AiReviewSettings, verification::VerificationSettings};

/// Relative location of a project definition inside its root.
pub const PROJECT_CONFIG_PATH: &str = ".fluid-coding/project.json";
/// Relative location of the local project index inside the user's home.
pub const PROJECTS_INDEX_PATH: &str = ".fluid-coding/projects.json";

fn default_version() -> u32 {
    1
}

fn default_true() -> bool {
    true
}

/// Trust default declared by a project and overridable per repository. Same values as an agent run.
pub type ProjectTrust = crate::TrustMode;

/// One checkout inside a project workspace. `key` is stable across sessions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Repo {
    pub key: String,
    /// Relative to the workspace root. `.` is the single-repo / monorepo case. A pharo repo has no
    /// local checkout and omits it; code is reached through PLexus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_branch: Option<String>,
    /// Languages a plugin may activate for this repo. Empty means "all declared".
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trust: Option<ProjectTrust>,
    #[serde(default = "default_true")]
    pub trusted: bool,
}

impl Repo {
    /// Local checkout path, absent for a remote-only pharo repository.
    pub fn local_path(&self) -> Option<&str> {
        self.path.as_deref()
    }
}

/// Project-level defaults. These are declarations, not decisions taken by the core.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSettings {
    #[serde(default)]
    pub default_trust: ProjectTrust,
    #[serde(default)]
    pub plugins: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub task_providers: Vec<String>,
    /// Finding verification (#296): the test command and the budget. `None` keeps what the file has
    /// when a `PATCH` replaces the settings without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<VerificationSettings>,
    /// The AI review budget (#319). Edited from this computer only, like `verification`; `None` keeps
    /// what the file has when a `PATCH` replaces the settings without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_review: Option<AiReviewSettings>,
}

/// Kind of a typed cross-repo relation. No inference is implemented here: a producer must supply
/// the evidence (dependency manifest, import statement, or an explicit unknown marker).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RepoRelationKind {
    Dependency,
    Import,
    Unknown,
}

/// Extension point for cross-repo edges. This slice never infers or materialises edges; it only
/// carries relations that a later dependency/import provider records with provenance.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RepoRelation {
    pub from_repo: String,
    pub to_repo: String,
    pub kind: RepoRelationKind,
    pub target: String,
    /// Provenance such as `package.json`, `tsconfig.json` or `human`.
    pub evidence: String,
}

/// The persistent, location-independent part of a project (`.fluid-coding/project.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectManifest {
    #[serde(default = "default_version")]
    pub version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: ProjectKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pharo_config: Option<ProjectPharoConfig>,
    pub repos: Vec<Repo>,
    #[serde(default)]
    pub settings: ProjectSettings,
    #[serde(default)]
    pub relations: Vec<RepoRelation>,
}

/// A manifest bound to a local root. Serialises as one flat wire object. For a pharo project the
/// root holds metadata only; source lives in the declared remote repository and its live image.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    #[serde(default = "default_version")]
    pub version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: ProjectKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pharo_config: Option<ProjectPharoConfig>,
    pub workspace_root: String,
    pub repos: Vec<Repo>,
    pub active_repo: String,
    #[serde(default)]
    pub settings: ProjectSettings,
    #[serde(default)]
    pub relations: Vec<RepoRelation>,
}

/// Entry in `~/.fluid-coding/projects.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRef {
    pub id: String,
    pub name: String,
    pub root: String,
    /// Locally selected repo for this checkout; part of workspace state, not the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_repo: Option<String>,
}

/// Local, network-free index of known project roots.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectIndex {
    #[serde(default = "default_version")]
    pub version: u32,
    pub projects: Vec<ProjectRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_id: Option<String>,
}
