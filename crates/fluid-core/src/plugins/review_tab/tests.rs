use super::*;

const FIXTURE: &str = include_str!("../../../../../fixtures/contracts/review-tabs.json");

fn file(path: &str, text: &str) -> ReviewTabPluginFile {
    ReviewTabPluginFile {
        path: path.into(),
        contents: Ok(text.into()),
    }
}

fn structure_json(id: &str) -> String {
    format!(
        r#"{{"id":"{id}","version":"1.2.0","title":"Core structure","kind":"structure","capabilities":["model:analysis"]}}"#
    )
}

fn error_code(text: &str) -> ReviewTabErrorCode {
    parse_review_tab_manifest(text).expect_err("refused").code
}

#[test]
fn builtin_tabs_are_valid_and_ordered() {
    let catalog = ReviewTabCatalog::build(&builtin_review_tabs(), Vec::new());
    assert!(catalog.errors.is_empty(), "{:?}", catalog.errors);
    let ids: Vec<&str> = catalog
        .tabs
        .iter()
        .map(|t| t.manifest.id.as_str())
        .collect();
    assert_eq!(ids, ["changes", "structure", "structure-graph", "analysis"]);
    assert!(
        catalog
            .tabs
            .iter()
            .all(|t| t.source == ReviewTabSource::Builtin)
    );
}

#[test]
fn structure_tab_reads_the_model_analysis() {
    let manifest = StructureTab.manifest();
    assert_eq!(manifest.kind, ReviewTabKind::Structure);
    assert_eq!(manifest.title, "Structure");
    assert!(
        manifest
            .capabilities
            .contains(&ReviewTabCapability::ModelAnalysis)
    );
    manifest.validate().expect("valid");
}

#[test]
fn structure_graph_tab_reads_the_model_analysis() {
    let manifest = StructureGraphTab.manifest();
    assert_eq!(manifest.id, "structure-graph");
    assert_eq!(manifest.kind, ReviewTabKind::StructureGraph);
    assert_eq!(manifest.capabilities, [ReviewTabCapability::ModelAnalysis]);
    manifest.validate().expect("valid");
}

#[test]
fn structure_graph_kind_is_serialized_kebab_case() {
    assert_eq!(
        serde_json::to_string(&ReviewTabKind::StructureGraph).expect("serialize"),
        r#""structure-graph""#
    );
    let manifest = parse_review_tab_manifest(
        r#"{"id":"core-graph","version":"1.0.0","title":"Core graph","kind":"structure-graph","capabilities":["model:analysis"]}"#,
    )
    .expect("valid");
    assert_eq!(manifest.kind, ReviewTabKind::StructureGraph);
    assert_eq!(
        error_code(
            r#"{"id":"core-graph","version":"1.0.0","title":"Core graph","kind":"structure-graph","capabilities":["diff:read"]}"#
        ),
        ReviewTabErrorCode::MissingCapability
    );
}

#[test]
fn a_valid_manifest_parses() {
    let manifest = parse_review_tab_manifest(&structure_json("core-structure")).expect("valid");
    assert_eq!(manifest.id, "core-structure");
    assert_eq!(manifest.capabilities, [ReviewTabCapability::ModelAnalysis]);
}

#[test]
fn invalid_manifests_get_typed_errors() {
    use ReviewTabErrorCode as Code;
    let base = |field: &str| structure_json("x").replace(r#""id":"x""#, field);
    assert_eq!(error_code("not json"), Code::InvalidJson);
    assert_eq!(error_code("[]"), Code::InvalidJson);
    assert_eq!(
        error_code(&structure_json("x").replace("structure\",", "graph\",")),
        Code::InvalidJson
    );
    assert_eq!(
        error_code(&structure_json("x").replace("}", r#","extra":1}"#)),
        Code::InvalidJson
    );
    assert_eq!(error_code(&base(r#""id":"  ""#)), Code::BlankField);
    assert_eq!(error_code(&base(r#""id":"Bad Id""#)), Code::InvalidId);
    assert_eq!(error_code(&base(r#""id":"../up""#)), Code::InvalidId);
    assert_eq!(
        error_code(&base(&format!(r#""id":"{}""#, "a".repeat(41)))),
        Code::InvalidId
    );
    assert_eq!(
        error_code(&structure_json("x").replace("1.2.0", "1.2")),
        Code::InvalidVersion
    );
    assert_eq!(
        error_code(&structure_json("x").replace("Core structure", &"t".repeat(41))),
        Code::TitleTooLong
    );
    assert_eq!(
        error_code(&structure_json("x").replace(
            r#"["model:analysis"]"#,
            r#"["model:analysis","model:analysis"]"#
        )),
        Code::DuplicateCapability
    );
    assert_eq!(
        error_code(&structure_json("x").replace(r#""model:analysis""#, r#""diff:read""#)),
        Code::MissingCapability
    );
}

#[test]
fn discovery_keeps_valid_plugins_and_reports_the_rest() {
    let files = vec![
        file(
            ".fluid/plugins/a/plugin.json",
            &structure_json("core-structure"),
        ),
        file(".fluid/plugins/b/plugin.json", &structure_json("structure")),
        file(".fluid/plugins/c/plugin.json", "{"),
        ReviewTabPluginFile {
            path: ".fluid/plugins/d/plugin.json".into(),
            contents: Err("permission denied".into()),
        },
        file(
            ".fluid/plugins/e/plugin.json",
            &structure_json("core-structure"),
        ),
    ];
    let catalog = ReviewTabCatalog::build(&builtin_review_tabs(), files);
    let ids: Vec<&str> = catalog
        .tabs
        .iter()
        .map(|t| t.manifest.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "changes",
            "structure",
            "structure-graph",
            "analysis",
            "core-structure"
        ]
    );
    assert_eq!(catalog.tabs[4].source, ReviewTabSource::Project);
    let codes: Vec<(&str, ReviewTabErrorCode)> = catalog
        .errors
        .iter()
        .map(|e| (e.path.as_str(), e.code))
        .collect();
    assert_eq!(
        codes,
        [
            (
                ".fluid/plugins/b/plugin.json",
                ReviewTabErrorCode::DuplicateId
            ),
            (
                ".fluid/plugins/c/plugin.json",
                ReviewTabErrorCode::InvalidJson
            ),
            (
                ".fluid/plugins/d/plugin.json",
                ReviewTabErrorCode::Unreadable
            ),
            (
                ".fluid/plugins/e/plugin.json",
                ReviewTabErrorCode::DuplicateId
            ),
        ]
    );
}

#[test]
fn shared_fixture_round_trips_and_matches_the_builtins() {
    let catalog: ReviewTabCatalog = serde_json::from_str(FIXTURE).expect("fixture parses");
    let builtin = ReviewTabCatalog::build(&builtin_review_tabs(), Vec::new());
    let shape = |c: &ReviewTabCatalog| -> Vec<(String, ReviewTabKind, ReviewTabSource)> {
        c.tabs
            .iter()
            .filter(|t| t.source == ReviewTabSource::Builtin)
            .map(|t| (t.manifest.id.clone(), t.manifest.kind, t.source))
            .collect()
    };
    assert_eq!(shape(&catalog), shape(&builtin));
    for tab in &catalog.tabs {
        tab.manifest.validate().expect("fixture tabs are valid");
    }
    assert_eq!(
        catalog.errors[0].code,
        ReviewTabErrorCode::MissingCapability
    );
    let again: ReviewTabCatalog =
        serde_json::from_value(serde_json::to_value(&catalog).expect("serialize")).expect("parse");
    assert_eq!(again, catalog);
}
