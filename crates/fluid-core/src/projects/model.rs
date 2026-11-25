use serde::{Deserialize, Serialize};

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

/// Trust default declared by a project and overridable per repository.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProjectTrust {
    #[default]
    Propose,
    Edit,
    Auto,
}

/// One checkout inside a project workspace. `key` is stable across sessions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Repo {
    pub key: String,
    /// Relative to the workspace root. `.` is the single-repo / monorepo case.
    pub path: String,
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
    pub repos: Vec<Repo>,
    #[serde(default)]
    pub settings: ProjectSettings,
    #[serde(default)]
    pub relations: Vec<RepoRelation>,
}

/// A manifest bound to a local checkout. Serialises as one flat wire object.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    #[serde(default = "default_version")]
    pub version: u32,
    pub id: String,
    pub name: String,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::{
        ProjectError, namespaced_key, path::scope_path, repo_key_from_path, split_namespaced_key,
        validate_id, validate_repo_key,
    };
    use std::path::Path;

    fn repo(key: &str, path: &str) -> Repo {
        Repo {
            key: key.into(),
            path: path.into(),
            remote_url: None,
            default_branch: None,
            languages: Vec::new(),
            trust: None,
            trusted: true,
        }
    }

    fn manifest() -> ProjectManifest {
        ProjectManifest {
            version: 1,
            id: "fluid-coding".into(),
            name: "Fluid Coding".into(),
            repos: vec![repo("web", "apps/web"), repo("core", "crates/core")],
            settings: ProjectSettings::default(),
            relations: Vec::new(),
        }
    }

    #[test]
    fn manifest_validates_members_and_defaults_to_the_first_repo() {
        let project = manifest()
            .into_project("/work/fluid", None)
            .expect("project");
        assert_eq!(project.active_repo, "web");
        assert_eq!(project.trust_for("core"), ProjectTrust::Propose);
        assert_eq!(project.version, 1);
        assert_eq!(project.settings.default_trust, ProjectTrust::Propose);
    }

    #[test]
    fn rejects_duplicate_keys_and_unknown_active_repo() {
        let mut duplicated = manifest();
        duplicated.repos.push(repo("web", "other"));
        assert_eq!(
            duplicated.validate(),
            Err(ProjectError::DuplicateRepoKey("web".into()))
        );
        assert!(matches!(
            manifest().into_project("/work/fluid", Some("missing")),
            Err(ProjectError::UnknownRepo(_))
        ));
    }

    #[test]
    fn validates_ids_keys_and_blank_text() {
        assert!(validate_id("fluid-coding").is_ok());
        assert!(validate_id(" ").is_err());
        assert!(validate_id("a/b").is_err());
        assert!(validate_repo_key("apps/web").is_err());
        assert!(validate_repo_key("Web").is_err());
        assert!(validate_repo_key("web_2").is_ok());
        assert_eq!(repo_key_from_path("apps/./Web UI"), "apps-web-ui");
        assert_eq!(repo_key_from_path(""), "repo");
    }

    #[test]
    fn namespaces_provider_keys_without_touching_the_provider() {
        assert_eq!(
            namespaced_key("web", "src/a.ts#run").expect("key"),
            "web::src/a.ts#run"
        );
        assert_eq!(
            split_namespaced_key("web::src/a.ts#run"),
            Some(("web".into(), "src/a.ts#run".into()))
        );
        assert!(namespaced_key("web", "a::b").is_err());
        assert_eq!(split_namespaced_key("Bad::key"), None);
    }

    #[test]
    fn relation_kinds_are_typed_extension_points() {
        let mut value = manifest();
        value.relations.push(RepoRelation {
            from_repo: "web".into(),
            to_repo: "core".into(),
            kind: RepoRelationKind::Dependency,
            target: "@fluid/core".into(),
            evidence: "package.json".into(),
        });
        assert!(value.validate().is_ok());
        value.relations[0].to_repo = "unknown".into();
        assert!(matches!(
            value.validate(),
            Err(ProjectError::InvalidRelation(_))
        ));
    }

    #[test]
    fn scopes_paths_inside_the_declared_member_repo() {
        let project = manifest()
            .into_project("/work/fluid", None)
            .expect("project");
        let scoped = scope_path("/work/fluid", &project.repos, "web", "src/app.ts").expect("scope");
        assert_eq!(
            scoped.absolute_path,
            Path::new("/work/fluid/apps/web/src/app.ts")
        );
        assert_eq!(scoped.repo_key, "web");
        assert!(scope_path("/work/fluid", &project.repos, "web", "../core/lib.rs").is_err());
        assert!(scope_path("/work/fluid", &project.repos, "nope", "a.ts").is_err());
    }

    #[test]
    fn index_accepts_a_known_active_project() {
        let index = ProjectIndex {
            version: 1,
            projects: vec![ProjectRef {
                id: "fluid-coding".into(),
                name: "Fluid Coding".into(),
                root: "/work/fluid".into(),
                active_repo: Some("web".into()),
            }],
            active_id: Some("fluid-coding".into()),
        };
        assert!(index.validate().is_ok());
    }
}
