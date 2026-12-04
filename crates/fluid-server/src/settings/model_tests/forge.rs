//! The forge plugin choice: default, validation, and what the saved file may hold.

use super::*;
use crate::settings::{forge_view::ForgeProviderView, model::SettingsError};

fn patch(provider: &str, plugin: Option<&str>) -> GeneralSettingsPatch {
    GeneralSettingsPatch {
        forge_plugins: BTreeMap::from([(provider.to_string(), plugin.map(str::to_string))]),
        ..GeneralSettingsPatch::default()
    }
}

/// Shared with the zod tests (`packages/contracts/src/settings.test.ts`).
const FIXTURE: &str = include_str!("../../../../../fixtures/contracts/settings-forge-plugins.json");

#[test]
fn the_shared_fixture_round_trips_through_the_rust_structs() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture");
    let views: Vec<ForgeProviderView> =
        serde_json::from_value(fixture["view"].clone()).expect("view");
    assert_eq!(serde_json::to_value(&views).expect("json"), fixture["view"]);
    let unavailable: ForgeProviderView =
        serde_json::from_value(fixture["unavailable"].clone()).expect("unavailable");
    assert!(unavailable.error.is_some());
    let patch: GeneralSettingsPatch =
        serde_json::from_value(fixture["patch"].clone()).expect("patch");
    assert_eq!(patch.forge_plugins["github"].as_deref(), Some("refforge"));
    assert_eq!(patch.forge_plugins["gitlab"], None);
}

#[test]
fn no_choice_is_the_default_and_the_builtin_is_never_stored() {
    let mut settings = GeneralSettings::default();
    assert!(settings.forge_plugins.is_empty());
    apply_patch(&mut settings, &patch("github", Some("refforge"))).expect("choose");
    assert_eq!(settings.forge_plugins["github"], "refforge");
    apply_patch(&mut settings, &patch("github", Some("forge:github"))).expect("builtin");
    assert!(settings.forge_plugins.is_empty());
    apply_patch(&mut settings, &patch("gitlab", Some("refforge"))).expect("choose");
    apply_patch(&mut settings, &patch("gitlab", None)).expect("clear");
    assert!(settings.forge_plugins.is_empty());
}

#[test]
fn an_unknown_provider_or_a_malformed_id_is_refused_before_anything_changes() {
    let mut settings = GeneralSettings::default();
    assert_eq!(
        apply_patch(&mut settings, &patch("gitea", Some("refforge"))),
        Err(SettingsError::UnknownForgeProvider("gitea".into()))
    );
    let bad = apply_patch(&mut settings, &patch("github", Some("bad id; rm")));
    assert!(matches!(bad, Err(SettingsError::InvalidForgePlugin { .. })));
    assert_eq!(settings, GeneralSettings::default());
}

#[test]
fn a_saved_file_keeps_only_choices_that_still_make_sense() {
    let loaded = GeneralSettings {
        forge_plugins: BTreeMap::from([
            ("github".to_string(), "refforge".to_string()),
            ("gitlab".to_string(), "forge:gitlab".to_string()),
            ("gitea".to_string(), "other".to_string()),
        ]),
        ..GeneralSettings::default()
    };
    let kept = sanitize(loaded).expect("sanitized");
    assert_eq!(
        kept.forge_plugins,
        BTreeMap::from([("github".to_string(), "refforge".to_string())])
    );
}
