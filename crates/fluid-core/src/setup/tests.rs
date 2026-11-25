use super::*;
use crate::{ProjectError, TrustMode};
use serde_json::Value;

const SETUP_FIXTURE: &str = include_str!("../../../../fixtures/contracts/setup.json");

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
        repos: vec![SetupRepoProposal {
            repo_key: "repo".into(),
            path: ".".into(),
            languages: vec![],
        }],
        plugins: vec![SetupPluginChoice {
            id: "fake".into(),
            enabled: true,
            reason: "scan".into(),
        }],
        trust: TrustMode::Propose,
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
        repos: vec![SetupRepoProposal {
            repo_key: "repo".into(),
            path: "../outside".into(),
            languages: vec![],
        }],
        plugins: vec![SetupPluginChoice {
            id: "hallucinated".into(),
            enabled: true,
            reason: String::new(),
        }],
        trust: TrustMode::Propose,
        task_provider: SetupTaskProvider::Local,
        questions: vec![],
        warnings: vec![],
    };
    assert!(matches!(
        validate_proposal(&proposal, &[]),
        Err(SetupError::Project(ProjectError::InvalidPath { .. }))
    ));
    let mut valid = proposal;
    valid.repos[0].path = ".".into();
    assert_eq!(
        validate_proposal(&valid, &[]),
        Err(SetupError::UnknownPlugin("hallucinated".into()))
    );
}
