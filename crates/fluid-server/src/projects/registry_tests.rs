use super::{CreateProjectRequest, ProjectPatch, ProjectRegistry};
use crate::projects::files::{write_json, write_project};
use fluid_core::{
    PROJECT_CONFIG_PATH, PROJECTS_INDEX_PATH, ProjectIndex, ProjectKind, ProjectManifest,
    ProjectRef, Repo,
};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, path::PathBuf};

struct Sandbox {
    root: PathBuf,
    home: PathBuf,
}

impl Sandbox {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "fluid-projects-{tag}-{nanos}-{}",
            std::process::id()
        ));
        let root = base.join("workspace");
        let home = base.join("home");
        fs::create_dir_all(&root).expect("workspace");
        fs::create_dir_all(&home).expect("home");
        Self { root, home }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let parent = self.root.parent().expect("sandbox parent");
        let _ = fs::remove_dir_all(parent);
    }
}

fn manifest(id: &str, name: &str) -> ProjectManifest {
    ProjectManifest {
        version: 1,
        id: id.into(),
        name: name.into(),
        kind: ProjectKind::Local,
        pharo_config: None,
        repos: vec![Repo {
            key: "web".into(),
            path: Some("apps/web".into()),
            remote_url: None,
            default_branch: None,
            languages: Vec::new(),
            trust: None,
            trusted: true,
        }],
        settings: fluid_core::ProjectSettings::default(),
        relations: Vec::new(),
    }
}

#[test]
fn falls_back_to_one_implicit_repo_without_touching_the_home() {
    let sandbox = Sandbox::new("fallback");
    let registry = ProjectRegistry::in_home(&sandbox.root, sandbox.home.clone()).expect("registry");
    let active = registry.active().expect("active");
    assert_eq!(active.id, "default");
    assert_eq!(active.active_repo, "main");
    assert_eq!(active.repos[0].path.as_deref(), Some("."));
    assert!(!sandbox.home.join(PROJECTS_INDEX_PATH).exists());
}

#[test]
fn loads_projects_from_the_index_and_the_workspace() {
    let sandbox = Sandbox::new("load");
    let indexed = sandbox.home.join("indexed");
    fs::create_dir_all(indexed.join(".fluid-coding")).expect("indexed dir");
    write_project(
        &manifest("indexed", "Indexed")
            .into_project(indexed.to_string_lossy().to_string(), None)
            .expect("project"),
    )
    .expect("write project");
    let workspace = manifest("workspace", "Workspace")
        .into_project(sandbox.root.to_string_lossy().to_string(), None)
        .expect("project");
    write_project(&workspace).expect("write workspace project");
    let index = ProjectIndex {
        version: 1,
        projects: vec![ProjectRef {
            id: "indexed".into(),
            name: "Indexed".into(),
            root: indexed.to_string_lossy().to_string(),
            active_repo: None,
        }],
        active_id: Some("indexed".into()),
    };
    write_json(&sandbox.home.join(PROJECTS_INDEX_PATH), &index).expect("write index");

    let registry = ProjectRegistry::in_home(&sandbox.root, sandbox.home.clone()).expect("registry");
    assert_eq!(registry.list().len(), 2);
    assert_eq!(registry.active_id(), "indexed");
    assert_eq!(registry.repos("workspace").expect("repos").len(), 1);
}

#[test]
fn a_settings_patch_keeps_the_verification_block_it_does_not_mention() {
    let sandbox = Sandbox::new("verification-keep");
    let mut registry =
        ProjectRegistry::in_home(&sandbox.root, sandbox.home.clone()).expect("registry");
    let verification = fluid_core::VerificationSettings {
        test_command: vec!["cargo".into(), "test".into()],
        ..Default::default()
    };
    registry
        .upsert(CreateProjectRequest {
            id: "atlas".into(),
            name: "Atlas".into(),
            root: sandbox.root.to_string_lossy().to_string(),
            kind: ProjectKind::Local,
            pharo_config: None,
            repos: vec![Repo {
                key: "web".into(),
                path: Some(".".into()),
                remote_url: None,
                default_branch: None,
                languages: Vec::new(),
                trust: None,
                trusted: true,
            }],
            settings: fluid_core::ProjectSettings {
                verification: Some(verification.clone()),
                ..Default::default()
            },
            relations: Vec::new(),
            active_repo: None,
        })
        .expect("upsert");
    let patched = registry
        .patch(
            "atlas",
            ProjectPatch {
                settings: Some(fluid_core::ProjectSettings {
                    tags: vec!["x".into()],
                    ..Default::default()
                }),
                ..ProjectPatch::default()
            },
        )
        .expect("patch");
    assert_eq!(patched.settings.tags, ["x"]);
    assert_eq!(patched.settings.verification, Some(verification.clone()));

    // A create or setup that does not mention it (same id) keeps it too.
    let again = registry
        .upsert(CreateProjectRequest {
            id: "atlas".into(),
            name: "Atlas again".into(),
            root: sandbox.root.to_string_lossy().to_string(),
            kind: ProjectKind::Local,
            pharo_config: None,
            repos: vec![Repo {
                key: "web".into(),
                path: Some(".".into()),
                remote_url: None,
                default_branch: None,
                languages: Vec::new(),
                trust: None,
                trusted: true,
            }],
            settings: fluid_core::ProjectSettings::default(),
            relations: Vec::new(),
            active_repo: None,
        })
        .expect("upsert again");
    assert_eq!(again.settings.verification, Some(verification));

    // The same id on another root starts from nothing: the command was trusted for the first root only.
    let elsewhere = sandbox.root.join("elsewhere");
    fs::create_dir_all(&elsewhere).expect("dir");
    let moved = registry
        .upsert(CreateProjectRequest {
            id: "atlas".into(),
            name: "Atlas moved".into(),
            root: elsewhere.to_string_lossy().to_string(),
            kind: ProjectKind::Local,
            pharo_config: None,
            repos: vec![Repo {
                key: "web".into(),
                path: Some(".".into()),
                remote_url: None,
                default_branch: None,
                languages: Vec::new(),
                trust: None,
                trusted: true,
            }],
            settings: fluid_core::ProjectSettings::default(),
            relations: Vec::new(),
            active_repo: None,
        })
        .expect("upsert elsewhere");
    assert_eq!(moved.settings.verification, None);
}

#[test]
fn a_settings_patch_keeps_the_ai_review_block_it_does_not_mention() {
    let sandbox = Sandbox::new("ai-review-keep");
    let mut registry =
        ProjectRegistry::in_home(&sandbox.root, sandbox.home.clone()).expect("registry");
    let block = fluid_core::ai_review::AiReviewSettings {
        max_files: Some(7),
        ..Default::default()
    };
    let request =
        |settings: fluid_core::ProjectSettings, root: &std::path::Path| CreateProjectRequest {
            id: "atlas".into(),
            name: "Atlas".into(),
            root: root.to_string_lossy().to_string(),
            kind: ProjectKind::Local,
            pharo_config: None,
            repos: vec![Repo {
                key: "web".into(),
                path: Some(".".into()),
                remote_url: None,
                default_branch: None,
                languages: Vec::new(),
                trust: None,
                trusted: true,
            }],
            settings,
            relations: Vec::new(),
            active_repo: None,
        };
    let with_block = fluid_core::ProjectSettings {
        ai_review: Some(block.clone()),
        ..Default::default()
    };
    registry
        .upsert(request(with_block, &sandbox.root))
        .expect("upsert");
    let patch = ProjectPatch {
        settings: Some(fluid_core::ProjectSettings {
            tags: vec!["x".into()],
            ..Default::default()
        }),
        ..ProjectPatch::default()
    };
    let patched = registry.patch("atlas", patch).expect("patch");
    assert_eq!(patched.settings.ai_review, Some(block.clone()));
    let again = registry
        .upsert(request(
            fluid_core::ProjectSettings::default(),
            &sandbox.root,
        ))
        .expect("upsert again");
    assert_eq!(again.settings.ai_review, Some(block));
    // The same id on another root starts from nothing.
    let elsewhere = sandbox.root.join("elsewhere");
    fs::create_dir_all(&elsewhere).expect("dir");
    let moved = registry
        .upsert(request(fluid_core::ProjectSettings::default(), &elsewhere))
        .expect("upsert elsewhere");
    assert_eq!(moved.settings.ai_review, None);
}

#[test]
fn create_patch_and_activate_persist_to_local_files() {
    let sandbox = Sandbox::new("mutate");
    let mut registry =
        ProjectRegistry::in_home(&sandbox.root, sandbox.home.clone()).expect("registry");
    let request = CreateProjectRequest {
        id: "atlas".into(),
        name: "Atlas".into(),
        root: sandbox.root.to_string_lossy().to_string(),
        kind: ProjectKind::Local,
        pharo_config: None,
        repos: vec![
            Repo {
                key: "web".into(),
                path: Some("apps/web".into()),
                remote_url: None,
                default_branch: None,
                languages: Vec::new(),
                trust: None,
                trusted: true,
            },
            Repo {
                key: "core".into(),
                path: Some("crates/core".into()),
                remote_url: None,
                default_branch: None,
                languages: Vec::new(),
                trust: None,
                trusted: true,
            },
        ],
        settings: fluid_core::ProjectSettings::default(),
        relations: Vec::new(),
        active_repo: None,
    };
    let created = registry.upsert(request).expect("upsert");
    assert_eq!(created.active_repo, "web");
    let config = sandbox.root.join(PROJECT_CONFIG_PATH);
    assert!(config.exists());
    let persisted: ProjectManifest =
        serde_json::from_str(&fs::read_to_string(&config).expect("read config")).expect("json");
    assert_eq!(persisted.id, "atlas");

    let patched = registry
        .patch(
            "atlas",
            ProjectPatch {
                name: Some("Atlas workspace".into()),
                active_repo: Some("core".into()),
                ..ProjectPatch::default()
            },
        )
        .expect("patch");
    assert_eq!(patched.name, "Atlas workspace");
    assert_eq!(patched.active_repo, "core");

    let mut reloaded =
        ProjectRegistry::in_home(&sandbox.root, sandbox.home.clone()).expect("reload");
    assert_eq!(reloaded.active().expect("active").active_repo, "core");
    assert_eq!(reloaded.active_id(), "atlas");
    assert!(reloaded.activate("missing").is_err());
}

#[test]
fn a_project_with_a_legacy_trust_loads_at_task() {
    for legacy in ["propose", "edit"] {
        let sandbox = Sandbox::new(&format!("legacy-{legacy}"));
        let mut value = serde_json::to_value(manifest("atlas", "Atlas")).expect("manifest json");
        value["settings"]["defaultTrust"] = serde_json::json!("auto");
        value["repos"][0]["trust"] = serde_json::json!(legacy);
        let config = sandbox.root.join(PROJECT_CONFIG_PATH);
        fs::create_dir_all(config.parent().expect("parent")).expect("dir");
        fs::write(&config, value.to_string()).expect("write");
        let registry = ProjectRegistry::in_home(&sandbox.root, sandbox.home.clone())
            .expect("a legacy repo trust does not stop the registry");
        let project = registry.get("atlas").expect("project loaded");
        assert_eq!(project.repos[0].trust, Some(fluid_core::TrustMode::Task));
        assert_eq!(project.settings.default_trust, fluid_core::TrustMode::Auto);

        value["settings"]["defaultTrust"] = serde_json::json!(legacy);
        fs::write(&config, value.to_string()).expect("write");
        let project = crate::projects::files::read_project(&sandbox.root, None)
            .expect("a legacy default trust does not stop loading")
            .expect("project present");
        assert_eq!(project.settings.default_trust, fluid_core::TrustMode::Task);
    }
}
