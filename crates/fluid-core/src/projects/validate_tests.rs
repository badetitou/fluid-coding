use crate::projects::{
    ProjectError, ProjectKind, ProjectManifest, ProjectPharoConfig, ProjectSettings, Repo,
    validate_remote_repo_url,
};

fn remote_repo(key: &str, url: &str) -> Repo {
    Repo {
        key: key.into(),
        path: None,
        remote_url: Some(url.into()),
        default_branch: Some("main".into()),
        languages: Vec::new(),
        trust: None,
        trusted: true,
    }
}

fn pharo_manifest() -> ProjectManifest {
    ProjectManifest {
        version: 1,
        id: "plexus-model".into(),
        name: "Plexus model".into(),
        kind: ProjectKind::Pharo,
        pharo_config: Some(ProjectPharoConfig::default()),
        repos: vec![remote_repo(
            "model",
            "https://github.com/badetitou/Model.git",
        )],
        settings: ProjectSettings::default(),
        relations: Vec::new(),
    }
}

#[test]
fn pharo_manifest_needs_no_local_path() {
    let manifest = pharo_manifest();
    assert!(manifest.validate().is_ok());
    let project = manifest
        .into_project("~/.fluid-coding/projects/plexus-model", None)
        .expect("pharo project");
    assert_eq!(project.kind, ProjectKind::Pharo);
    assert_eq!(project.active_repo, "model");
    assert_eq!(project.repos[0].local_path(), None);
}

#[test]
fn pharo_repo_requires_a_repo_url() {
    let mut manifest = pharo_manifest();
    manifest.repos[0].remote_url = None;
    assert_eq!(
        manifest.validate(),
        Err(ProjectError::MissingRemoteUrl("model".into()))
    );
    manifest.repos[0].remote_url = Some("http://127.0.0.1:4000".into());
    assert!(matches!(
        manifest.validate(),
        Err(ProjectError::InvalidRemoteUrl(_))
    ));
}

#[test]
fn local_repo_still_requires_a_local_path() {
    let mut manifest = pharo_manifest();
    manifest.kind = ProjectKind::Local;
    manifest.repos[0].remote_url = None;
    assert_eq!(
        manifest.validate(),
        Err(ProjectError::MissingRepoPath("model".into()))
    );
}

#[test]
fn remote_repo_urls_accept_forges_and_reject_non_repos() {
    for url in [
        "https://github.com/badetitou/fluid-coding.git",
        "http://gitlab.example.com/group/project",
        "ssh://git@gitlab.example.com/group/project.git",
        "git@github.com:badetitou/Model.git",
        "git://example.com/team/repo",
    ] {
        assert!(
            validate_remote_repo_url(url).is_ok(),
            "expected `{url}` to be valid"
        );
    }
    for url in [
        "",
        "not a url",
        "https://example.com",
        "http://127.0.0.1:4000",
        "https://example.com/owner/repo?token=x",
        "git@github.com:owner",
        "/local/path",
    ] {
        assert!(
            validate_remote_repo_url(url).is_err(),
            "expected `{url}` to be invalid"
        );
    }
}
