//! Tests for the agent browser URL rules and page building (ADR-0052).

use super::*;

fn domain_url(text: &str) -> Url {
    Url::parse(text).expect("test url")
}

#[test]
fn bare_host_becomes_https() {
    let url = parse_page_url("  example.com/docs ").expect("valid");
    assert_eq!(url.as_str(), "https://example.com/docs");
}

#[test]
fn empty_and_malformed_input_is_invalid_url() {
    assert!(matches!(
        parse_page_url("   "),
        Err(BrowserError::InvalidUrl(_))
    ));
    assert!(matches!(
        parse_page_url("https://exa mple.com"),
        Err(BrowserError::InvalidUrl(_))
    ));
}

#[test]
fn only_http_and_https_are_allowed() {
    assert_eq!(
        parse_page_url("file:///etc/hosts"),
        Err(BrowserError::UnsupportedScheme("file".into()))
    );
    assert_eq!(
        parse_page_url("javascript://example.com/%0aalert(1)"),
        Err(BrowserError::UnsupportedScheme("javascript".into()))
    );
}

#[test]
fn credentials_are_refused() {
    assert!(matches!(
        parse_page_url("https://user:secret@example.com"),
        Err(BrowserError::InvalidUrl(_))
    ));
}

#[test]
fn local_and_private_hosts_are_blocked() {
    for blocked in [
        "http://localhost:8080/api/tasks",
        "http://app.localhost/",
        "http://intranet/",
        "http://127.0.0.1:7878/",
        "http://10.1.2.3/",
        "http://192.168.0.10/",
        "http://169.254.169.254/latest/meta-data",
        "http://0.0.0.0/",
        "http://[::1]:7878/",
        "http://[fd00::1]/",
        "http://[fe80::1]/",
        "http://[::ffff:127.0.0.1]/",
    ] {
        assert!(
            matches!(parse_page_url(blocked), Err(BrowserError::BlockedHost(_))),
            "{blocked} should be blocked"
        );
    }
}

#[test]
fn public_hosts_are_allowed() {
    for allowed in [
        "https://example.com",
        "http://93.184.216.34/",
        "https://[2606:4700::1111]/",
    ] {
        assert!(
            parse_page_url(allowed).is_ok(),
            "{allowed} should be allowed"
        );
    }
}

#[test]
fn redirect_targets_are_checked_with_the_same_rules() {
    assert!(validate_url(&domain_url("http://127.0.0.1/admin")).is_err());
    assert!(validate_url(&domain_url("https://example.com/next")).is_ok());
}

#[test]
fn build_page_flags_truncation() {
    let long = "a".repeat(MAX_TEXT_CHARS + 5);
    let page = build_page(
        &domain_url("https://example.com/"),
        &format!("<p>{long}</p>"),
        ContentKind::Html,
    );
    assert!(page.text_truncated);
    assert_eq!(page.text.chars().count(), MAX_TEXT_CHARS);
    assert_eq!(page.url, "https://example.com/");
}

#[test]
fn plain_text_is_not_parsed_as_markup() {
    let page = build_page(
        &domain_url("https://example.com/notes.txt"),
        "5 < 6\n  and <b>bold</b>",
        ContentKind::PlainText,
    );
    assert_eq!(page.text, "5 < 6 and <b>bold</b>");
    assert_eq!(page.title, None);
}

#[test]
fn page_wire_shape_matches_the_shared_fixture() {
    const FIXTURE: &str = include_str!("../../../fixtures/contracts/browser-page.json");
    let page = build_page(
        &domain_url("https://example.com/docs"),
        "<html><head><title>Fixture page</title></head><body><h1>Hello</h1><p>world</p></body></html>",
        ContentKind::Html,
    );
    let expected: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    assert_eq!(serde_json::to_value(&page).expect("serialize"), expected);
}

#[test]
fn error_codes_are_stable() {
    assert_eq!(BrowserError::TooLarge.code(), "too_large");
    assert_eq!(BrowserError::NoPageOpen.code(), "no_page");
    assert_eq!(BrowserError::HttpStatus(404).code(), "http_status");
}
