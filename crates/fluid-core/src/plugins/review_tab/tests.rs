use super::*;

fn digest_json(id: &str) -> String {
    format!(
        r#"{{"id":"{id}","version":"1.2.0","title":"Session digest","kind":"session-analysis","capabilities":["sessions:read"]}}"#
    )
}

fn error_code(text: &str) -> ReviewTabErrorCode {
    parse_review_tab_manifest(text).expect_err("refused").code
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
