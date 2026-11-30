use std::path::Path;

use crate::projects::{
    DEFAULT_PHARO_COMMAND, DEFAULT_PHARO_PROJECT, ProjectError, ProjectIndex, ProjectKind,
    ProjectManifest, ProjectPharoConfig, ProjectRef, ProjectSettings, ProjectTrust, Repo,
    RepoRelation, RepoRelationKind, namespaced_key, path::scope_path, repo_key_from_path,
    split_namespaced_key, validate_id, validate_repo_key,
};

fn repo(key: &str, path: &str) -> Repo {
    Repo {
        key: key.into(),
        path: Some(path.into()),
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
        kind: ProjectKind::Local,
        pharo_config: None,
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
fn manifests_without_kind_are_local() {
    let manifest: ProjectManifest = serde_json::from_str(
        r#"{"id":"legacy","name":"Legacy","repos":[{"key":"web","path":"."}]}"#,
    )
    .expect("legacy manifest");
    assert_eq!(manifest.kind, ProjectKind::Local);
    assert_eq!(manifest.pharo_config, None);
    assert!(manifest.validate().is_ok());
    let json = serde_json::to_value(&manifest).expect("serialize");
    assert_eq!(json["kind"], "local");
    assert!(json.get("pharoConfig").is_none());
}

#[test]
fn pharo_config_defaults_to_plexus() {
    let config: ProjectPharoConfig =
        serde_json::from_str(r#"{"mode":"plexus"}"#).expect("pharo config");
    assert_eq!(config, ProjectPharoConfig::default());
    assert_eq!(config.command, DEFAULT_PHARO_COMMAND);
    assert_eq!(config.project, DEFAULT_PHARO_PROJECT);
    let json = serde_json::to_value(&config).expect("serialize");
    assert_eq!(json["mode"], "plexus");
    assert_eq!(json["project"], ".");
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
