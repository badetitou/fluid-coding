//! Pure, I/O-free model for local projects and their member repositories.
//!
//! Providers keep local keys; this layer adds `<repoKey>::` prefixes. Cross-repo relations are a
//! typed extension point only: no dependency or import inference happens here.

mod error;
mod kind;
mod model;
mod path;
mod validate;

pub use error::ProjectError;
pub use kind::{
    DEFAULT_PHARO_COMMAND, DEFAULT_PHARO_PROJECT, ProjectKind, ProjectPharoConfig, ProjectPharoMode,
};
pub use model::{
    PROJECT_CONFIG_PATH, PROJECTS_INDEX_PATH, Project, ProjectIndex, ProjectManifest, ProjectRef,
    ProjectSettings, ProjectTrust, Repo, RepoRelation, RepoRelationKind,
};
pub use path::{ScopedPath, scope_path, validate_file_path, validate_relative_path};
pub use validate::{
    namespaced_key, repo_key_from_path, split_namespaced_key, validate_id,
    validate_remote_repo_url, validate_repo_key,
};

#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod validate_tests;

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT_FIXTURE: &str = include_str!("../../../../fixtures/contracts/project.json");
    const PHARO_FIXTURE: &str = include_str!("../../../../fixtures/contracts/pharo-project.json");

    #[test]
    fn shared_project_fixture_matches_the_rust_contract() {
        let project: Project = serde_json::from_str(PROJECT_FIXTURE).expect("project fixture");
        assert_eq!(project.id, "atlas");
        assert_eq!(project.name, "Atlas workspace");
        assert_eq!(project.kind, ProjectKind::Local);
        assert_eq!(project.pharo_config, None);
        assert_eq!(project.workspace_root, "/work/atlas");
        assert_eq!(project.active_repo, "web");
        assert_eq!(project.repos.len(), 2);
        assert_eq!(project.repos[1].key, "core");
        assert_eq!(project.settings.default_trust, ProjectTrust::Ask);
        let verification = project
            .settings
            .verification
            .as_ref()
            .expect("verification");
        assert_eq!(verification.test_command, ["cargo", "test", "--workspace"]);
        assert_eq!(verification.budget().max_findings, 3);
        assert_eq!(verification.budget().finding_timeout_secs, 240);
        let ai_review = project.settings.ai_review.as_ref().expect("aiReview");
        assert_eq!(ai_review.budget().max_files, 20);
        assert_eq!(ai_review.budget().timeout_secs, 120);
        assert_eq!(
            ai_review.budget().max_findings,
            40,
            "absent takes the default"
        );
        assert_eq!(project.relations.len(), 1);
        assert_eq!(project.relations[0].kind, RepoRelationKind::Dependency);
        assert_eq!(project.relations[0].evidence, "package.json");
        project.validate().expect("valid fixture");
        let scoped = project
            .scope_path("web", "src/app.ts")
            .expect("fixture path");
        assert_eq!(
            scoped.absolute_path,
            std::path::Path::new("/work/atlas/apps/web/src/app.ts")
        );
        assert_eq!(
            namespaced_key("core", "src/lib.rs#run").expect("namespaced"),
            "core::src/lib.rs#run"
        );
    }

    #[test]
    fn shared_project_fixture_also_deserialises_as_a_manifest() {
        let project: Project = serde_json::from_str(PROJECT_FIXTURE).expect("project fixture");
        let manifest = ProjectManifest {
            version: project.version,
            id: project.id,
            name: project.name,
            kind: project.kind,
            pharo_config: project.pharo_config,
            repos: project.repos,
            settings: project.settings,
            relations: project.relations,
        };
        assert!(manifest.validate().is_ok());
    }

    #[test]
    fn shared_pharo_fixture_round_trips_without_a_local_path() {
        let value: serde_json::Value = serde_json::from_str(PHARO_FIXTURE).expect("pharo json");
        let project: Project = serde_json::from_value(value.clone()).expect("pharo project");
        assert_eq!(project.kind, ProjectKind::Pharo);
        assert_eq!(project.repos[0].local_path(), None);
        assert_eq!(
            project.repos[0].remote_url.as_deref(),
            Some("https://github.com/badetitou/Model.git")
        );
        project.validate().expect("valid pharo fixture");
        assert_eq!(serde_json::to_value(&project).expect("serialize"), value);
    }
}
