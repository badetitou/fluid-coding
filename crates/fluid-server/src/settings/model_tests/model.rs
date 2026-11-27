use super::*;
use crate::settings::model::{claude_models, command_for_model, is_valid_model_name};

#[test]
fn defaults_have_five_known_providers_and_no_selection() {
    let settings = GeneralSettings::default();
    assert_eq!(settings.version, 1);
    assert_eq!(settings.selected, None);
    assert!(settings.commands.is_empty());
    assert_eq!(settings.theme, DEFAULT_THEME);
    assert_eq!(settings.rail_position, RailPosition::Left);
    assert_eq!(
        PROVIDERS.map(|provider| (provider.id, provider.label, provider.default_command)),
        [
            ("opencode", "opencode", "opencode run --format json"),
            ("codex", "Codex", "codex exec --json"),
            ("claude", "Claude", "claude -p --output-format json"),
            ("copilot", "Copilot", "copilot -p"),
            ("ollama", "Ollama", ""),
        ]
    );
    assert_eq!(
        PROVIDERS.last().and_then(|provider| provider.model_command),
        Some("ollama run {model}")
    );
}

#[test]
fn theme_ids_are_stable_and_validated() {
    assert_eq!(
        THEMES,
        [
            "fluid-dark",
            "badetitou-light",
            "badetitou-dark",
            "solarized-light",
            "solarized-dark",
            "high-contrast",
        ]
    );
    assert!(THEMES.iter().copied().all(is_known_theme));
    assert!(!is_known_theme("badetitou"));
    assert_eq!(
        serde_json::from_str::<GeneralSettings>(r#"{"version":1}"#).expect("old config"),
        GeneralSettings::default()
    );
    assert_eq!(
        serde_json::from_str::<GeneralSettings>(r#"{"version":1,"theme":"solarized-dark"}"#)
            .expect("themed config")
            .theme,
        "solarized-dark"
    );
}

#[test]
fn patch_distinguishes_absent_from_null_and_ignores_unknown_keys() {
    let empty: GeneralSettingsPatch = serde_json::from_str(r#"{"unrelated":true}"#).expect("patch");
    assert_eq!(empty.selected, None);
    assert_eq!(empty.theme, None);
    assert_eq!(empty.rail_position, None);
    let clear: GeneralSettingsPatch = serde_json::from_str(r#"{"selected":null}"#).expect("patch");
    assert_eq!(clear.selected, Some(None));
    let set: GeneralSettingsPatch = serde_json::from_str(r#"{"selected":"codex"}"#).expect("patch");
    assert_eq!(set.selected, Some(Some("codex".into())));
    let themed: GeneralSettingsPatch =
        serde_json::from_str(r#"{"theme":"high-contrast"}"#).expect("patch");
    assert_eq!(themed.theme.as_deref(), Some("high-contrast"));
    let positioned: GeneralSettingsPatch =
        serde_json::from_str(r#"{"railPosition":"right"}"#).expect("patch");
    assert_eq!(positioned.rail_position, Some(RailPosition::Right));
}

#[test]
fn patch_rejects_unknown_ids_and_shell_metacharacters() {
    let mut settings = GeneralSettings::default();
    let patch = GeneralSettingsPatch {
        selected: Some(Some("opencode".into())),
        commands: BTreeMap::from([("codex".into(), " codex --full-access ".into())]),
        clear_commands: Vec::new(),
        theme: Some("badetitou-dark".into()),
        rail_position: Some(RailPosition::Right),
        session_tracing: Some(false),
        capture_gen_ai_content: Some(true),
        confirm_branch_delete: None,
        changes_view_mode: None,
    };
    apply_patch(&mut settings, &patch).expect("valid patch");
    assert_eq!(settings.selected.as_deref(), Some("opencode"));
    assert_eq!(settings.theme, "badetitou-dark");
    assert_eq!(settings.rail_position, RailPosition::Right);
    assert!(!settings.session_tracing, "tracing can be disabled");
    assert!(
        settings.capture_gen_ai_content,
        "content capture is explicit opt-in"
    );
    assert_eq!(
        settings.commands.get("codex").unwrap(),
        "codex --full-access"
    );

    let unknown = GeneralSettingsPatch {
        selected: Some(Some("gemini".into())),
        commands: BTreeMap::new(),
        clear_commands: Vec::new(),
        theme: None,
        rail_position: None,
        session_tracing: None,
        capture_gen_ai_content: None,
        confirm_branch_delete: None,
        changes_view_mode: None,
    };
    assert!(apply_patch(&mut settings, &unknown).is_err());
    assert_eq!(settings.selected.as_deref(), Some("opencode"));

    let unknown_theme = GeneralSettingsPatch {
        selected: None,
        commands: BTreeMap::new(),
        clear_commands: Vec::new(),
        theme: Some("neon".into()),
        rail_position: None,
        session_tracing: None,
        capture_gen_ai_content: None,
        confirm_branch_delete: None,
        changes_view_mode: None,
    };
    assert!(apply_patch(&mut settings, &unknown_theme).is_err());
    assert_eq!(settings.theme, "badetitou-dark");

    let unknown_command_id = GeneralSettingsPatch {
        selected: None,
        commands: BTreeMap::from([("gemini".into(), "gemini".into())]),
        clear_commands: Vec::new(),
        theme: None,
        rail_position: None,
        session_tracing: None,
        capture_gen_ai_content: None,
        confirm_branch_delete: None,
        changes_view_mode: None,
    };
    assert!(apply_patch(&mut settings, &unknown_command_id).is_err());

    for command in [
        "",
        "  ",
        "claude -p; rm -rf /",
        "claude | tee x",
        "claude `id`",
        "claude\nwhoami",
        "claude \"x\"",
    ] {
        let patch = GeneralSettingsPatch {
            selected: None,
            commands: BTreeMap::from([("claude".into(), command.into())]),
            clear_commands: Vec::new(),
            theme: None,
            rail_position: None,
            session_tracing: None,
            capture_gen_ai_content: None,
            confirm_branch_delete: None,
            changes_view_mode: None,
        };
        assert!(apply_patch(&mut settings, &patch).is_err(), "{command}");
    }
    assert!(!settings.commands.contains_key("claude"));

    let clear = GeneralSettingsPatch {
        selected: Some(None),
        commands: BTreeMap::new(),
        clear_commands: Vec::new(),
        theme: None,
        rail_position: None,
        session_tracing: None,
        capture_gen_ai_content: None,
        confirm_branch_delete: None,
        changes_view_mode: None,
    };
    apply_patch(&mut settings, &clear).expect("clear");
    assert_eq!(settings.selected, None);
}

#[test]
fn selection_resolves_to_an_overridable_command() {
    assert_eq!(selected_command(&GeneralSettings::default()), None);
    assert_eq!(provider_label("codex"), Some("Codex"));
    assert_eq!(provider_label("unknown"), None);

    let mut settings = GeneralSettings {
        selected: Some("claude".into()),
        ..GeneralSettings::default()
    };
    assert_eq!(
        selected_command(&settings),
        Some(("claude".into(), "claude -p --output-format json".into()))
    );

    settings
        .commands
        .insert("claude".into(), "claude -p --verbose".into());
    assert_eq!(
        selected_command(&settings),
        Some(("claude".into(), "claude -p --verbose".into()))
    );
}

#[test]
fn session_tracing_defaults_on_but_content_capture_defaults_off() {
    let legacy: GeneralSettings =
        serde_json::from_str(r#"{"version":1,"theme":"fluid-dark"}"#).expect("legacy settings");
    assert!(legacy.session_tracing);
    assert!(!legacy.capture_gen_ai_content);
    assert_eq!(sanitize(legacy.clone()), Some(legacy.clone()));

    let mut settings = legacy;
    let patch = GeneralSettingsPatch {
        session_tracing: Some(false),
        capture_gen_ai_content: Some(true),
        confirm_branch_delete: None,
        changes_view_mode: None,
        ..Default::default()
    };
    apply_patch(&mut settings, &patch).expect("valid patch");
    assert!(!settings.session_tracing);
    assert!(settings.capture_gen_ai_content);
    let round_trip: GeneralSettings =
        serde_json::from_str(&serde_json::to_string(&settings).expect("serialize"))
            .expect("deserialize");
    assert_eq!(round_trip, settings);

    let unchanged = GeneralSettingsPatch::default();
    apply_patch(&mut settings, &unchanged).expect("empty patch");
    assert!(!settings.session_tracing);
    assert!(settings.capture_gen_ai_content);
}

#[test]
fn branch_delete_confirmation_defaults_on_and_survives_a_round_trip() {
    let legacy: GeneralSettings =
        serde_json::from_str(r#"{"version":1,"theme":"fluid-dark"}"#).expect("legacy settings");
    assert!(
        legacy.confirm_branch_delete,
        "confirmation is on unless the user opts out"
    );

    let mut settings = legacy;
    apply_patch(
        &mut settings,
        &GeneralSettingsPatch {
            confirm_branch_delete: Some(false),
            ..Default::default()
        },
    )
    .expect("valid patch");
    assert!(!settings.confirm_branch_delete);
    assert!(settings.session_tracing, "other settings are untouched");
    let round_trip: GeneralSettings =
        serde_json::from_str(&serde_json::to_string(&settings).expect("serialize"))
            .expect("deserialize");
    assert!(!round_trip.confirm_branch_delete);
}

#[test]
fn changes_view_mode_defaults_to_list_and_survives_a_round_trip() {
    let legacy: GeneralSettings =
        serde_json::from_str(r#"{"version":1,"theme":"fluid-dark"}"#).expect("legacy settings");
    assert_eq!(legacy.changes_view_mode, ChangesViewMode::List);
    assert_eq!(sanitize(legacy.clone()), Some(legacy.clone()));

    let mut settings = legacy;
    apply_patch(
        &mut settings,
        &GeneralSettingsPatch {
            changes_view_mode: Some(ChangesViewMode::Tree),
            ..Default::default()
        },
    )
    .expect("valid patch");
    assert_eq!(settings.changes_view_mode, ChangesViewMode::Tree);
    let round_trip: GeneralSettings =
        serde_json::from_str(&serde_json::to_string(&settings).expect("serialize"))
            .expect("deserialize");
    assert_eq!(round_trip.changes_view_mode, ChangesViewMode::Tree);
    assert!(
        serde_json::from_str::<GeneralSettings>(r#"{"version":1,"changesViewMode":"grid"}"#)
            .is_err(),
        "unknown modes are rejected"
    );
}

#[test]
fn claude_lists_known_models_but_keeps_its_default_until_one_is_chosen() {
    let catalog = ModelCatalog::from([("claude".to_string(), claude_models())]);
    assert_eq!(claude_models(), ["opus", "sonnet", "haiku"]);

    let initial = GeneralSettings {
        selected: Some("claude".into()),
        ..GeneralSettings::default()
    };
    assert_eq!(
        selected_command_with_models(&initial, &catalog),
        Some(("claude".into(), "claude -p --output-format json".into())),
        "default stays the initial choice: no model flag is proposed"
    );

    let chosen = GeneralSettings {
        selected: Some("claude".into()),
        commands: BTreeMap::from([(
            "claude".into(),
            "claude -p --output-format json --model sonnet".into(),
        )]),
        ..GeneralSettings::default()
    };
    assert_eq!(
        selected_command_with_models(&chosen, &catalog),
        Some((
            "claude".into(),
            "claude -p --output-format json --model sonnet".into()
        ))
    );
}

#[test]
fn clearing_a_provider_drops_its_override_back_to_the_proposal() {
    let mut settings: GeneralSettings = serde_json::from_str(
        r#"{"version":1,"selected":"claude","commands":{"claude":"claude -p --output-format json --model opus"}}"#,
    )
    .expect("settings");
    let reset: GeneralSettingsPatch =
        serde_json::from_str(r#"{"clearCommands":["claude"]}"#).expect("patch");
    apply_patch(&mut settings, &reset).expect("blank clears");
    assert!(!settings.commands.contains_key("claude"));
    assert_eq!(
        selected_command(&settings),
        Some(("claude".into(), "claude -p --output-format json".into()))
    );
}

#[test]
fn a_run_model_is_validated_and_built_from_the_provider_template() {
    assert_eq!(
        command_for_model("claude", "opus"),
        Ok("claude -p --output-format json --model opus".into())
    );
    assert_eq!(
        command_for_model("ollama", "qwen2.5-coder:7b"),
        Ok("ollama run qwen2.5-coder:7b".into())
    );
    assert!(command_for_model("claude", "opus; rm -rf /").is_err());
    assert!(command_for_model("claude", "two words").is_err());
    assert!(command_for_model("codex", "sonnet").is_err());
    assert!(command_for_model("gemini", "sonnet").is_err());
    assert!(is_valid_model_name("llama3:latest"));
    assert!(!is_valid_model_name(""));
}
