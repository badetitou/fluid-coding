use super::*;
use crate::{ProjectError, ProjectKind, TrustMode};
use serde_json::Value;

const SETUP_FIXTURE: &str = include_str!("../../../../fixtures/contracts/setup.json");
const PHARO_SETUP_FIXTURE: &str = include_str!("../../../../fixtures/contracts/pharo-setup.json");

#[test]
fn shared_setup_fixture_matches_the_rust_wire_types() {
    let value: Value = serde_json::from_str(SETUP_FIXTURE).expect("fixture json");
    let status: SetupStatus = serde_json::from_value(value["status"].clone()).expect("status");
    assert!(status.needs_setup && !status.llm_available);
    assert_eq!(status.available_plugins[0].id, "ts-static");
    let chat: SetupRequest = serde_json::from_value(value["request"].clone()).expect("chat");
    assert_eq!(
        chat.chat_text(),
        Some("I want to work on fluid at ~/dev/fluid")
    );
    let guided: SetupRequest = serde_json::from_value(value["guided"].clone()).expect("guided");
    assert_eq!(guided.guided().root, "~/dev/fluid");
    let proposal: SetupProposal =
        serde_json::from_value(value["proposal"].clone()).expect("proposal");
    assert_eq!(proposal.source, SetupSource::Mixed);
    assert_eq!(proposal.project.name, "fluid");
    let apply: SetupApplyRequest = serde_json::from_value(value["apply"].clone()).expect("apply");
    assert!(apply.allow_permissions.is_empty());
    let result: SetupApplyResult = serde_json::from_value(value["result"].clone()).expect("result");
    assert_eq!(result.project_id, "fluid");
    assert_eq!(result.launch_path, "/");
}

#[test]
fn shared_pharo_setup_fixture_matches_the_rust_wire_types() {
    let value: Value = serde_json::from_str(PHARO_SETUP_FIXTURE).expect("pharo setup json");
    let guided: SetupGuidedInput =
        serde_json::from_value(value["guided"].clone()).expect("guided input");
    assert_eq!(guided.kind, ProjectKind::Pharo);
    assert_eq!(guided.repos[0].path, None);
    assert_eq!(
        serde_json::to_value(&guided).expect("serialize"),
        value["guided"]
    );

    let proposal: SetupProposal =
        serde_json::from_value(value["proposal"].clone()).expect("proposal");
    assert_eq!(proposal.kind, ProjectKind::Pharo);
    assert_eq!(proposal.task_provider, SetupTaskProvider::Github);
    assert_eq!(proposal.plugins[0].id, "pharo-live");
    assert_eq!(
        proposal.permissions,
        vec![SetupPermission::NetworkOut, SetupPermission::ProcessSpawn]
    );
    assert_eq!(
        proposal.repos[0].remote_url.as_deref(),
        Some("https://github.com/badetitou/Model.git")
    );
    validate_proposal(&proposal, &["pharo-live".to_string()]).expect("valid pharo proposal");
    assert_eq!(
        serde_json::to_value(&proposal).expect("serialize"),
        value["proposal"]
    );
}

#[test]
fn parses_only_path_and_explicit_name_from_chat() {
    let hints = parse_chat("I want to work on project fluid at ~/dev/fluid.");
    assert_eq!(hints.name, "fluid");
    assert_eq!(hints.root, "~/dev/fluid");
    assert_eq!(
        parse_chat("set this up at /work/alpha, please").root,
        "/work/alpha"
    );
}

#[test]
fn detects_languages_from_file_names() {
    assert_eq!(
        languages_from_files(&[
            "package.json".into(),
            "src/main.ts".into(),
            "pom.xml".into(),
            "Core.tonel".into()
        ]),
        ["java", "pharo", "typescript"]
    );
}

#[test]
fn rejects_unsafe_roots_and_traversal() {
    assert!(validate_root_text("~/dev/fluid").is_ok());
    assert!(validate_root_text("/tmp/fluid").is_ok());
    assert!(validate_root_text("/tmp/../etc").is_err());
    assert!(validate_root_text("C:\\work").is_err());
    assert!(validate_root_text(" ").is_err());
}

#[test]
fn drops_hallucinated_plugins_with_warnings() {
    let choices = vec![
        SetupPluginChoice {
            id: "fake".into(),
            enabled: true,
            reason: String::new(),
        },
        SetupPluginChoice {
            id: "imaginary".into(),
            enabled: true,
            reason: String::new(),
        },
    ];
    let (kept, warnings) = filter_plugins(choices, &["fake".to_string()]);
    assert_eq!(kept.len(), 1);
    assert!(warnings[0].contains("imaginary"));
}

#[test]
fn enrichment_changes_only_wording() {
    let proposal = SetupProposal {
        source: SetupSource::Deterministic,
        project: SetupProject {
            name: "workspace".into(),
            root: "/work/x".into(),
        },
        kind: ProjectKind::Local,
        pharo_config: None,
        repos: vec![SetupRepoProposal {
            repo_key: "repo".into(),
            path: Some(".".into()),
            remote_url: None,
            languages: vec![],
        }],
        plugins: vec![SetupPluginChoice {
            id: "fake".into(),
            enabled: true,
            reason: "scan".into(),
        }],
        permissions: Vec::new(),
        trust: TrustMode::Task,
        task_provider: SetupTaskProvider::Local,
        questions: vec![],
        warnings: vec![],
    };
    let enrichment = SetupEnrichment {
        name: Some("Atlas".into()),
        reasons: [("fake".into(), "friendly agent".into())]
            .into_iter()
            .collect(),
    };
    let merged = merge_enrichment(proposal.clone(), Some(enrichment));
    assert_eq!(merged.source, SetupSource::Mixed);
    assert_eq!(merged.project.name, "Atlas");
    assert_eq!(merged.project.root, proposal.project.root);
    assert_eq!(merged.repos, proposal.repos);
    assert_eq!(merged.plugins[0].reason, "friendly agent");
}

#[test]
fn validation_rejects_unknown_plugin_on_apply() {
    let proposal = SetupProposal {
        source: SetupSource::Deterministic,
        project: SetupProject {
            name: "Atlas".into(),
            root: "/work/x".into(),
        },
        kind: ProjectKind::Local,
        pharo_config: None,
        repos: vec![SetupRepoProposal {
            repo_key: "repo".into(),
            path: Some("../outside".into()),
            remote_url: None,
            languages: vec![],
        }],
        plugins: vec![SetupPluginChoice {
            id: "hallucinated".into(),
            enabled: true,
            reason: String::new(),
        }],
        permissions: Vec::new(),
        trust: TrustMode::Task,
        task_provider: SetupTaskProvider::Local,
        questions: vec![],
        warnings: vec![],
    };
    assert!(matches!(
        validate_proposal(&proposal, &[]),
        Err(SetupError::Project(ProjectError::InvalidPath { .. }))
    ));
    let mut valid = proposal;
    valid.repos[0].path = Some(".".into());
    assert_eq!(
        validate_proposal(&valid, &[]),
        Err(SetupError::UnknownPlugin("hallucinated".into()))
    );
}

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

#[test]
fn languages_from_files_detects_rust_markers() {
    assert_eq!(
        languages_from_files(&["Cargo.toml".into(), "src/lib.rs".into()]),
        vec!["rust".to_string()]
    );
    assert_eq!(
        languages_from_files(&["src/main.rs".into(), "README.md".into()]),
        vec!["rust".to_string()]
    );
    assert!(!languages_from_files(&["src/main.rs".into()]).contains(&"java".to_string()));
}

#[test]
fn language_metadata_comes_from_model_detect() {
    let rust = model_detect::spec("rust").expect("rust spec");
    assert!(rust.extensions.contains(&"rs"));
    assert!(rust.markers.contains(&"Cargo.toml"));
    assert!(is_language_file_name("Cargo.toml"));
    assert!(is_language_file_name("src/main.rs"));
    assert!(is_language_file_name("Core.tonel"));
    assert!(!is_language_file_name("README.md"));
}

#[test]
fn setup_input_with_a_legacy_trust_is_refused_by_name() {
    let input: SetupGuidedInput = serde_json::from_str("{}").expect("defaults");
    assert_eq!(input.trust, TrustMode::Task);
    for legacy in ["propose", "edit"] {
        let error = serde_json::from_str::<SetupGuidedInput>(&format!(r#"{{"trust":"{legacy}"}}"#))
            .expect_err("legacy trust refused")
            .to_string();
        assert!(error.contains(&format!("`{legacy}`")), "{error}");
        assert!(error.contains("task, ask, auto"), "{error}");
    }
}
