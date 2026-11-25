//! Pure, I/O-free model for local projects and their member repositories.
//!
//! Providers keep local keys; this layer adds `<repoKey>::` prefixes. Cross-repo relations are a
//! typed extension point only: no dependency or import inference happens here.

mod error;
mod model;
mod path;
mod validate;

pub use error::ProjectError;
pub use model::{
    PROJECT_CONFIG_PATH, PROJECTS_INDEX_PATH, Project, ProjectIndex, ProjectManifest, ProjectRef,
    ProjectSettings, ProjectTrust, Repo, RepoRelation, RepoRelationKind,
};
pub use path::{ScopedPath, scope_path, validate_file_path, validate_relative_path};
pub use validate::{
    namespaced_key, repo_key_from_path, split_namespaced_key, validate_id, validate_repo_key,
};

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT_FIXTURE: &str = include_str!("../../../../fixtures/contracts/project.json");

    #[test]
    fn shared_project_fixture_matches_the_rust_contract() {
        let project: Project = serde_json::from_str(PROJECT_FIXTURE).expect("project fixture");
        assert_eq!(project.id, "atlas");
        assert_eq!(project.name, "Atlas workspace");
        assert_eq!(project.workspace_root, "/work/atlas");
        assert_eq!(project.active_repo, "web");
        assert_eq!(project.repos.len(), 2);
        assert_eq!(project.repos[1].key, "core");
        assert_eq!(project.settings.default_trust, ProjectTrust::Edit);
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
            repos: project.repos,
            settings: project.settings,
            relations: project.relations,
        };
        assert!(manifest.validate().is_ok());
    }
}
