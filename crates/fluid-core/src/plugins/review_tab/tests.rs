use super::*;

const FIXTURE: &str = include_str!("../../../../../fixtures/contracts/review-tabs.json");

fn file(path: &str, text: &str) -> ReviewTabPluginFile {
    ReviewTabPluginFile {
        path: path.into(),
        contents: Ok(text.into()),
    }
}

fn digest_json(id: &str) -> String {
    format!(
        r#"{{"id":"{id}","version":"1.2.0","title":"Session digest","kind":"session-analysis","capabilities":["sessions:read"]}}"#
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
    assert_eq!(ids, ["changes", "analysis", "structure", "graph"]);
    assert!(
        catalog
            .tabs
            .iter()
            .all(|t| t.source == ReviewTabSource::Builtin)
    );
}

#[test]
fn a_valid_manifest_parses() {
    let manifest = parse_review_tab_manifest(&digest_json("session-digest")).expect("valid");
    assert_eq!(manifest.id, "session-digest");
    assert_eq!(manifest.capabilities, [ReviewTabCapability::SessionsRead]);
}

#[test]
fn invalid_manifests_get_typed_errors() {
    use ReviewTabErrorCode as Code;
    let base = |field: &str| digest_json("x").replace(r#""id":"x""#, field);
    assert_eq!(error_code("not json"), Code::InvalidJson);
    assert_eq!(error_code("[]"), Code::InvalidJson);
    assert_eq!(
        error_code(&digest_json("x").replace("session-analysis\",", "graph\",")),
        Code::InvalidJson
    );
    assert_eq!(
        error_code(&digest_json("x").replace("}", r#","extra":1}"#)),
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
        error_code(&digest_json("x").replace("1.2.0", "1.2")),
        Code::InvalidVersion
    );
    assert_eq!(
        error_code(&digest_json("x").replace("Session digest", &"t".repeat(41))),
        Code::TitleTooLong
    );
    assert_eq!(
        error_code(&digest_json("x").replace(
            r#"["sessions:read"]"#,
            r#"["sessions:read","sessions:read"]"#
        )),
        Code::DuplicateCapability
    );
    assert_eq!(
        error_code(&digest_json("x").replace(r#""sessions:read""#, r#""diff:read""#)),
        Code::MissingCapability
    );
}

#[test]
fn discovery_keeps_valid_plugins_and_reports_the_rest() {
    let files = vec![
        file(
            ".fluid/plugins/a/plugin.json",
            &digest_json("session-digest"),
        ),
        file(".fluid/plugins/b/plugin.json", &digest_json("analysis")),
        file(".fluid/plugins/c/plugin.json", "{"),
        ReviewTabPluginFile {
            path: ".fluid/plugins/d/plugin.json".into(),
            contents: Err("permission denied".into()),
        },
        file(
            ".fluid/plugins/e/plugin.json",
            &digest_json("session-digest"),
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
            "analysis",
            "structure",
            "graph",
            "session-digest"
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
