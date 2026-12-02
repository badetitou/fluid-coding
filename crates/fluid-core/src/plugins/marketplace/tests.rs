use std::collections::BTreeMap;

use super::*;

// Shared with the web contract tests (`packages/contracts/src/marketplace.test.ts`).
const CATALOG: &str = include_str!("../../../../../fixtures/contracts/plugin-catalog.json");
const VIEW: &str = include_str!("../../../../../fixtures/contracts/plugin-marketplace.json");

const SHA256_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn catalog_with(entry_json: &str) -> String {
    format!(r#"{{"version":1,"plugins":[{entry_json}]}}"#)
}

fn entry(id: &str, checksum: &str, source: &str) -> String {
    format!(
        r#"{{"id":"{id}","version":"1.0.0","description":"Demo.","source":"{source}","checksum":"{checksum}"}}"#
    )
}

const GOOD_SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn parses_the_shared_catalog_fixture_in_order() {
    let catalog = parse_plugin_catalog(CATALOG).expect("fixture parses");
    let ids: Vec<&str> = catalog.plugins.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["core-structure", "session-digest"]);
    let first = catalog.entry("core-structure").expect("entry");
    assert_eq!(first.version, "1.2.0");
    assert!(first.source.starts_with("https://"));
    assert_eq!(first.checksum.len(), 64);
    assert!(catalog.entry("missing").is_none());
}

#[test]
fn refuses_a_catalog_it_cannot_trust() {
    let upper = SHA256_ABC.to_uppercase();
    let cases: Vec<(String, &str)> = vec![
        ("not json".to_string(), "catalog is not valid JSON"),
        (
            r#"{"version":2,"plugins":[]}"#.to_string(),
            "catalog version 2 is not supported",
        ),
        (
            r#"{"version":1,"plugins":[],"extra":true}"#.to_string(),
            "catalog is not valid JSON",
        ),
        (
            catalog_with(&entry("Bad Id", GOOD_SUM, "https://x.test/p.json")),
            "must be lowercase letters",
        ),
        (
            catalog_with(&entry("ok", &upper, "https://x.test/p.json")),
            "checksum of plugin `ok` must be 64 lowercase hex",
        ),
        (
            catalog_with(&entry("ok", "abc", "https://x.test/p.json")),
            "checksum of plugin `ok`",
        ),
        (
            catalog_with(&entry("ok", GOOD_SUM, "file:///etc/passwd")),
            "source of plugin `ok` must be an http(s) URL",
        ),
        (
            catalog_with(&entry("ok", GOOD_SUM, "https://x.test/a b.json")),
            "source of plugin `ok`",
        ),
    ];
    for (text, expected) in &cases {
        let error = parse_plugin_catalog(text).expect_err(text);
        assert_eq!(error.code, MarketplaceErrorCode::InvalidCatalog, "{text}");
        assert!(
            error.message.contains(expected),
            "{text}: {}",
            error.message
        );
    }
}

#[test]
fn refuses_a_duplicate_id_and_a_blank_description() {
    let twice = format!(
        r#"{{"version":1,"plugins":[{a},{a}]}}"#,
        a = entry("same", GOOD_SUM, "https://x.test/p.json")
    );
    let error = parse_plugin_catalog(&twice).expect_err("duplicate");
    assert!(error.message.contains("listed twice"));

    let blank = catalog_with(
        r#"{"id":"ok","version":"1.0.0","description":"  ","source":"https://x.test/p.json","checksum":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}"#,
    );
    let error = parse_plugin_catalog(&blank).expect_err("blank");
    assert!(error.message.contains("has no description"));
}

#[test]
fn checksum_matches_sha256_and_refuses_other_bytes() {
    assert_eq!(sha256_hex(b"abc"), SHA256_ABC);
    assert!(verify_checksum(b"abc", SHA256_ABC).is_ok());
    let error = verify_checksum(b"abd", SHA256_ABC).expect_err("changed bytes");
    assert_eq!(error.code, MarketplaceErrorCode::ChecksumMismatch);
    assert!(error.message.contains("the download is"));
}

#[test]
fn settings_default_to_every_plugin_enabled() {
    let settings = parse_plugin_settings(r#"{"version":1}"#).expect("parses");
    assert!(settings.catalog_url.is_none());
    assert!(settings.is_enabled("anything"));
    assert_eq!(settings, PluginSettings::default());
}

#[test]
fn settings_round_trip_the_disabled_set_sorted() {
    let mut settings = PluginSettings {
        catalog_url: Some("https://plugins.example.com/catalog.json".into()),
        ..PluginSettings::default()
    };
    settings.set_enabled("zeta", false);
    settings.set_enabled("alpha", false);
    settings.set_enabled("zeta", true);
    assert!(!settings.is_enabled("alpha"));
    assert!(settings.is_enabled("zeta"));

    let text = serialize_plugin_settings(&settings).expect("serializes");
    assert!(text.ends_with('\n'));
    assert!(text.contains(r#""disabled": ["#));
    assert_eq!(parse_plugin_settings(&text).expect("re-parses"), settings);
}

#[test]
fn refuses_settings_it_cannot_trust() {
    for (text, expected) in [
        (r#"{"version":2}"#, "version 2 is not supported"),
        (
            r#"{"version":1,"catalogUrl":"ftp://x"}"#,
            "catalogUrl must be",
        ),
        (r#"{"version":1,"disabled":["Bad Id"]}"#, "is not valid"),
        (r#"{"version":1,"unknown":1}"#, "not valid JSON"),
    ] {
        let error = parse_plugin_settings(text).expect_err(text);
        assert_eq!(error.code, MarketplaceErrorCode::InvalidSettings, "{text}");
        assert!(
            error.message.contains(expected),
            "{text}: {}",
            error.message
        );
    }
}

#[test]
fn view_merges_catalog_installs_and_switches() {
    let catalog = parse_plugin_catalog(CATALOG).expect("fixture parses");
    let mut settings = PluginSettings::default();
    settings.set_enabled("session-digest", false);
    let installed = BTreeMap::from([
        ("core-structure".to_string(), "1.2.0".to_string()),
        ("session-digest".to_string(), "0.3.1".to_string()),
    ]);
    let view = build_marketplace_view(
        Some("https://plugins.example.com/catalog.json".into()),
        &catalog,
        &settings,
        &installed,
    );
    assert_eq!(view.plugins.len(), 2);
    assert_eq!(view.plugins[0].id, "core-structure");
    assert!(view.plugins[0].installed && view.plugins[0].enabled);
    assert_eq!(view.plugins[1].installed_version.as_deref(), Some("0.3.1"));
    assert!(view.plugins[1].installed && !view.plugins[1].enabled);

    let none_installed = build_marketplace_view(None, &catalog, &settings, &BTreeMap::new());
    assert!(
        none_installed
            .plugins
            .iter()
            .all(|p| !p.installed && !p.enabled)
    );
    assert!(none_installed.catalog_url.is_none());
}

#[test]
fn marketplace_view_fixture_round_trips() {
    let view: MarketplaceView = serde_json::from_str(VIEW).expect("fixture parses");
    assert_eq!(view.plugins.len(), 3);
    assert!(view.plugins[0].enabled);
    assert!(!view.plugins[1].enabled && view.plugins[1].installed);
    assert!(!view.plugins[2].installed && view.plugins[2].installed_version.is_none());
    let text = serde_json::to_string(&view).expect("serializes");
    let again: MarketplaceView = serde_json::from_str(&text).expect("re-parses");
    assert_eq!(again, view);
}
