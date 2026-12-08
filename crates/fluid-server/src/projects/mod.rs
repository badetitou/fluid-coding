//! File-backed local project registry. No network, no hosted service.

mod configured;
mod edits;
mod files;
mod registry;
pub(crate) mod trust_repair;

#[cfg(test)]
mod edit_guard_tests;
#[cfg(test)]
mod edit_test_support;
#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod registry_ai_review_tests;
#[cfg(test)]
mod registry_tests;

use fluid_core::{
    ProjectKind, ProjectManifest, ProjectPharoConfig, ProjectSettings, Repo, RepoRelation,
};
use serde::{Deserialize, Serialize};

pub(crate) use configured::configured_project;
pub(crate) use edits::{
    ApplyRequest, EditError, active_project, parse_trust, prepare, repo_for, scope, write_atomic,
};
pub(crate) use registry::{ProjectRegistry, RegistryError};

/// Body of `POST /api/projects`. The root is a local checkout; its config file is created there.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateProjectRequest {
    pub id: String,
    pub name: String,
    pub root: String,
    #[serde(default)]
    pub kind: ProjectKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pharo_config: Option<ProjectPharoConfig>,
    pub repos: Vec<Repo>,
    #[serde(default)]
    pub settings: ProjectSettings,
    #[serde(default)]
    pub relations: Vec<RepoRelation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_repo: Option<String>,
}

impl CreateProjectRequest {
    pub(crate) fn into_manifest(self) -> ProjectManifest {
        ProjectManifest {
            version: 1,
            id: self.id,
            name: self.name,
            kind: self.kind,
            pharo_config: self.pharo_config,
            repos: self.repos,
            settings: self.settings,
            relations: self.relations,
        }
    }
}

/// Body of `PATCH /api/projects/{id}`. Only declared fields are changed.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ProjectKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pharo_config: Option<ProjectPharoConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repos: Option<Vec<Repo>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<ProjectSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relations: Option<Vec<RepoRelation>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::ProjectTrust;

    #[test]
    fn create_request_defaults_to_the_first_repo() {
        let request: CreateProjectRequest = serde_json::from_str(
            r#"{"id":"atlas","name":"Atlas","root":"/work/atlas","repos":[{"key":"web","path":"."}]}"#,
        )
        .expect("request");
        assert!(request.active_repo.is_none());
        assert_eq!(request.settings.default_trust, ProjectTrust::Task);
        let manifest = request.into_manifest();
        assert_eq!(manifest.version, 1);
        assert!(manifest.relations.is_empty());
    }

    #[test]
    fn patch_tolerates_unknown_and_absent_fields() {
        let patch: ProjectPatch =
            serde_json::from_str(r#"{"activeRepo":"core","unknown":true}"#).expect("patch");
        assert_eq!(patch.active_repo.as_deref(), Some("core"));
        assert!(patch.name.is_none());
        assert!(patch.repos.is_none());
    }
}
