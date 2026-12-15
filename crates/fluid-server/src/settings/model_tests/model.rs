use super::*;
use crate::settings::model::{CaptureLevel, CaptureLevels, claude_models, is_valid_model_name};

fn all_levels() -> CaptureLevels {
    [
        CaptureLevel::ToolArgs,
        CaptureLevel::Messages,
        CaptureLevel::Results,
    ]
    .into_iter()
    .collect()
}

#[test]
fn defaults_have_five_known_providers_and_no_selection() {
    let settings = GeneralSettings::default();
    assert_eq!(settings.version, 1);
    assert_eq!(settings.default_agent, None);
    assert!(settings.commands.is_empty());
    assert_eq!(settings.theme, DEFAULT_THEME);
    assert_eq!(settings.rail_position, RailPosition::Left);
    assert_eq!(
        PROVIDERS.map(|provider| (provider.id, provider.label, provider.default_command)),
        [
            ("opencode", "opencode", "opencode acp"),
            ("codex", "Codex", "codex-acp"),
            ("claude", "Claude", "claude-agent-acp"),
            ("copilot", "Copilot", "copilot --acp"),
            ("dsh", "DeepSeek Harness", "dsh --profile acp"),
        ]
    );
    assert!(PROVIDERS.iter().all(|provider| provider.id != "ollama"));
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
    assert_eq!(empty.default_agent, None);
    assert_eq!(empty.theme, None);
    assert_eq!(empty.rail_position, None);
    let clear: GeneralSettingsPatch =
        serde_json::from_str(r#"{"defaultAgent":null}"#).expect("patch");
    assert_eq!(clear.default_agent, Some(None));
    let set: GeneralSettingsPatch =
        serde_json::from_str(r#"{"defaultAgent":"codex"}"#).expect("patch");
    assert_eq!(set.default_agent, Some(Some("codex".into())));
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
        default_agent: Some(Some("opencode".into())),
        commands: BTreeMap::from([("codex".into(), " codex --full-access ".into())]),
        clear_commands: Vec::new(),
        model_choices: BTreeMap::new(),
        theme: Some("badetitou-dark".into()),
        rail_position: Some(RailPosition::Right),
        session_tracing: Some(false),
        capture_content: Some(all_levels()),
        confirm_branch_delete: None,
        cleanup_closed_issue_branches: None,
        changes_view_mode: None,
        forge_plugins: Default::default(),
    };
    apply_patch(&mut settings, &patch).expect("valid patch");
    assert_eq!(settings.default_agent.as_deref(), Some("opencode"));
    assert_eq!(settings.theme, "badetitou-dark");
    assert_eq!(settings.rail_position, RailPosition::Right);
    assert!(!settings.session_tracing, "tracing can be disabled");
    assert!(
        settings.capture_content == all_levels(),
        "content capture is explicit opt-in"
    );
    assert_eq!(
        settings.commands.get("codex").unwrap(),
        "codex --full-access"
    );

    let unknown = GeneralSettingsPatch {
        capture_content: None,
        default_agent: Some(Some("not an id!".into())),
        commands: BTreeMap::new(),
        clear_commands: Vec::new(),
        model_choices: BTreeMap::new(),
        theme: None,
        rail_position: None,
        session_tracing: None,
        confirm_branch_delete: None,
        cleanup_closed_issue_branches: None,
        changes_view_mode: None,
        forge_plugins: Default::default(),
    };
    assert!(apply_patch(&mut settings, &unknown).is_err());
    assert_eq!(settings.default_agent.as_deref(), Some("opencode"));

    let unknown_theme = GeneralSettingsPatch {
        capture_content: None,
        default_agent: None,
        commands: BTreeMap::new(),
        clear_commands: Vec::new(),
        model_choices: BTreeMap::new(),
        theme: Some("neon".into()),
        rail_position: None,
        session_tracing: None,
        confirm_branch_delete: None,
        cleanup_closed_issue_branches: None,
        changes_view_mode: None,
        forge_plugins: Default::default(),
    };
    assert!(apply_patch(&mut settings, &unknown_theme).is_err());
    assert_eq!(settings.theme, "badetitou-dark");

    let unknown_command_id = GeneralSettingsPatch {
        capture_content: None,
        default_agent: None,
        commands: BTreeMap::from([("gemini".into(), "gemini".into())]),
        clear_commands: Vec::new(),
        model_choices: BTreeMap::new(),
        theme: None,
        rail_position: None,
        session_tracing: None,
        confirm_branch_delete: None,
        cleanup_closed_issue_branches: None,
        changes_view_mode: None,
        forge_plugins: Default::default(),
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
            capture_content: None,
            default_agent: None,
            commands: BTreeMap::from([("claude".into(), command.into())]),
            clear_commands: Vec::new(),
            model_choices: BTreeMap::new(),
            theme: None,
            rail_position: None,
            session_tracing: None,
            confirm_branch_delete: None,
            cleanup_closed_issue_branches: None,
            changes_view_mode: None,
            forge_plugins: Default::default(),
        };
        assert!(apply_patch(&mut settings, &patch).is_err(), "{command}");
    }
    assert!(!settings.commands.contains_key("claude"));

    let clear = GeneralSettingsPatch {
        capture_content: None,
        default_agent: Some(None),
        commands: BTreeMap::new(),
        clear_commands: Vec::new(),
        model_choices: BTreeMap::new(),
        theme: None,
        rail_position: None,
        session_tracing: None,
        confirm_branch_delete: None,
        cleanup_closed_issue_branches: None,
        changes_view_mode: None,
        forge_plugins: Default::default(),
    };
    apply_patch(&mut settings, &clear).expect("clear");
    assert_eq!(settings.default_agent, None);
}

#[test]
fn selection_resolves_to_an_overridable_command() {
    assert_eq!(selected_command(&GeneralSettings::default()), None);
    assert_eq!(provider_label("codex"), Some("Codex"));
    assert_eq!(provider_label("unknown"), None);

    let mut settings = GeneralSettings {
        default_agent: Some("claude-code".into()),
        ..GeneralSettings::default()
    };
    assert_eq!(
        selected_command(&settings),
        Some(("claude".into(), "claude-agent-acp".into()))
    );

    settings
        .commands
        .insert("claude".into(), "claude-agent-acp --verbose".into());
    assert_eq!(
        selected_command(&settings),
        Some(("claude".into(), "claude-agent-acp --verbose".into()))
    );
}

#[test]
fn session_tracing_defaults_on_but_content_capture_defaults_off() {
    let legacy: GeneralSettings =
        serde_json::from_str(r#"{"version":1,"theme":"fluid-dark"}"#).expect("legacy settings");
    assert!(legacy.session_tracing);
    assert!(legacy.capture_content.is_empty());
    assert_eq!(sanitize(legacy.clone()), Some(legacy.clone()));

    let mut settings = legacy;
    let patch = GeneralSettingsPatch {
        session_tracing: Some(false),
        capture_content: Some(all_levels()),
        confirm_branch_delete: None,
        cleanup_closed_issue_branches: None,
        changes_view_mode: None,
        forge_plugins: Default::default(),
        ..Default::default()
    };
    apply_patch(&mut settings, &patch).expect("valid patch");
    assert!(!settings.session_tracing);
    assert!(settings.capture_content == all_levels());
    let round_trip: GeneralSettings =
        serde_json::from_str(&serde_json::to_string(&settings).expect("serialize"))
            .expect("deserialize");
    assert_eq!(round_trip, settings);

    let unchanged = GeneralSettingsPatch::default();
    apply_patch(&mut settings, &unchanged).expect("empty patch");
    assert!(!settings.session_tracing);
    assert!(settings.capture_content == all_levels());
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
fn claude_lists_known_models_and_keeps_the_acp_command() {
    assert_eq!(claude_models(), ["opus", "sonnet", "haiku"]);
    let initial = GeneralSettings {
        default_agent: Some("claude-code".into()),
        ..GeneralSettings::default()
    };
    assert_eq!(
        selected_command(&initial),
        Some(("claude".into(), "claude-agent-acp".into())),
        "the model is applied over ACP, never through the command"
    );
}

#[test]
fn clearing_a_provider_drops_its_override_back_to_the_default() {
    let stored: GeneralSettings = serde_json::from_str(
        r#"{"version":1,"selected":"claude","commands":{"claude":"claude-agent-acp --verbose"}}"#,
    )
    .expect("settings");
    let mut settings = sanitize(stored).expect("sanitized");
    assert_eq!(
        selected_command(&settings),
        Some(("claude".into(), "claude-agent-acp --verbose".into()))
    );
    let reset: GeneralSettingsPatch =
        serde_json::from_str(r#"{"clearCommands":["claude"]}"#).expect("patch");
    apply_patch(&mut settings, &reset).expect("blank clears");
    assert!(!settings.commands.contains_key("claude"));
    assert_eq!(
        selected_command(&settings),
        Some(("claude".into(), "claude-agent-acp".into()))
    );
}

#[test]
fn model_names_are_validated() {
    assert!(is_valid_model_name("llama3:latest"));
    assert!(!is_valid_model_name(""));
}

#[test]
fn saved_pre_acp_overrides_read_as_the_acp_default() {
    let read = |json: &str| {
        let value: GeneralSettings = serde_json::from_str(json).expect("settings");
        sanitize(value).expect("sanitized")
    };
    let old = read(
        r#"{"version":1,"selected":"opencode","commands":{
            "opencode":"opencode run --format json",
            "claude":"claude -p --output-format json --model sonnet",
            "codex":"codex exec --json",
            "copilot":"copilot -p",
            "dsh":"dsh --profile custom"}}"#,
    );
    assert_eq!(
        old.commands,
        BTreeMap::from([("dsh".to_string(), "dsh --profile custom".to_string())]),
        "old overrides are dropped; a custom ACP command is kept"
    );
    assert_eq!(
        selected_command(&old),
        Some(("opencode".into(), "opencode acp".into()))
    );
    let custom = read(r#"{"version":1,"commands":{"claude":"claude-agent-acp --debug"}}"#);
    assert_eq!(
        custom.commands.get("claude").map(String::as_str),
        Some("claude-agent-acp --debug")
    );
    assert!(!is_pre_acp_command("claude", "claude-agent-acp"));
    assert!(!is_pre_acp_command("claude", "claude -pretend"));
}

#[test]
fn a_saved_ollama_selection_reads_as_no_selection() {
    let value: GeneralSettings = serde_json::from_str(
        r#"{"version":1,"selected":"ollama","commands":{"ollama":"ollama run llama3"},"theme":"solarized-dark"}"#,
    )
    .expect("settings");
    let settings = sanitize(value).expect("an old file still loads");
    assert_eq!(settings.default_agent, None);
    assert!(settings.commands.is_empty());
    assert_eq!(settings.theme, "solarized-dark", "other settings survive");
    assert_eq!(selected_command(&settings), None);
    let patch: GeneralSettingsPatch =
        serde_json::from_str(r#"{"defaultAgent":"ollama run"}"#).expect("patch");
    assert!(apply_patch(&mut GeneralSettings::default(), &patch).is_err());
}

#[test]
fn the_test_double_cannot_be_the_default_agent() {
    let patch: GeneralSettingsPatch =
        serde_json::from_str(r#"{"defaultAgent":"fake"}"#).expect("patch");
    let mut settings = GeneralSettings::default();
    let error = apply_patch(&mut settings, &patch).expect_err("fake is refused");
    assert_eq!(error.to_string(), "invalid agent id `fake`");
    assert_eq!(settings.default_agent, None);
}

#[test]
fn a_saved_provider_selection_migrates_to_the_matching_agent() {
    let read = |text: &str| {
        let value: GeneralSettings = serde_json::from_str(text).expect("settings");
        sanitize(value).expect("an old file still loads")
    };
    for (stored, agent) in [
        ("claude", Some("claude-code")),
        ("opencode", Some("opencode")),
        ("codex", Some("codex")),
        ("copilot", None),
        ("dsh", None),
        ("ollama", None),
    ] {
        let settings = read(&format!(r#"{{"version":1,"selected":"{stored}"}}"#));
        assert_eq!(settings.default_agent.as_deref(), agent, "{stored}");
    }
    // Every provider the catalogue knows is pinned: an addition without a mapping must fail here.
    for provider in PROVIDERS {
        let settings = read(&format!(r#"{{"version":1,"selected":"{}"}}"#, provider.id));
        let expected = match provider.id {
            "claude" => Some("claude-code"),
            "opencode" | "codex" => Some(provider.id),
            _ => None,
        };
        assert_eq!(
            settings.default_agent.as_deref(),
            expected,
            "{}",
            provider.id
        );
    }
    // Both keys in one file load, and the explicit one is never overwritten by the migration.
    for legacy in ["claude", "copilot", "ollama"] {
        let both = read(&format!(
            r#"{{"version":1,"selected":"{legacy}","defaultAgent":"extra-agent"}}"#
        ));
        assert_eq!(
            both.default_agent.as_deref(),
            Some("extra-agent"),
            "{legacy}"
        );
    }
    let current = read(r#"{"version":1,"defaultAgent":"extra-agent"}"#);
    assert_eq!(current.default_agent.as_deref(), Some("extra-agent"));
    let written = serde_json::to_string(&current).expect("serialize");
    assert!(
        written.contains(r#""defaultAgent":"extra-agent""#),
        "{written}"
    );
    assert!(!written.contains("selected"), "{written}");
}

#[test]
fn a_model_named_by_a_pre_acp_command_becomes_a_model_choice() {
    let value: GeneralSettings = serde_json::from_str(
        r#"{"version":1,"commands":{
            "claude":"claude -p --output-format json --model sonnet",
            "opencode":"opencode run -m ollama/qwen3.6 --format json",
            "codex":"codex exec --json -m gpt-x"}}"#,
    )
    .expect("settings");
    let settings = sanitize(value).expect("sanitized");
    assert_eq!(
        settings.model_choices,
        BTreeMap::from([
            ("claude".to_string(), "sonnet".to_string()),
            ("opencode".to_string(), "ollama/qwen3.6".to_string()),
        ]),
        "codex takes no model, so its old model is dropped"
    );
}

#[test]
fn model_choices_are_patched_validated_and_cleared() {
    let mut settings = GeneralSettings::default();
    let choose: GeneralSettingsPatch =
        serde_json::from_str(r#"{"modelChoices":{"claude":"opus"}}"#).expect("patch");
    apply_patch(&mut settings, &choose).expect("claude takes a model");
    assert_eq!(
        settings.model_choices.get("claude").map(String::as_str),
        Some("opus")
    );
    for bad in [
        r#"{"modelChoices":{"claude":"opus; ls"}}"#,
        r#"{"modelChoices":{"codex":"gpt-x"}}"#,
        r#"{"modelChoices":{"ollama":"llama3"}}"#,
    ] {
        let patch: GeneralSettingsPatch = serde_json::from_str(bad).expect("patch");
        assert!(apply_patch(&mut settings, &patch).is_err(), "{bad}");
    }
    assert_eq!(
        settings.model_choices.len(),
        1,
        "a refused patch changes nothing"
    );
    let clear: GeneralSettingsPatch =
        serde_json::from_str(r#"{"modelChoices":{"claude":null}}"#).expect("patch");
    apply_patch(&mut settings, &clear).expect("null clears");
    assert!(settings.model_choices.is_empty());
}

#[test]
fn issue_close_cleanup_defaults_on_and_survives_a_round_trip() {
    let legacy: GeneralSettings =
        serde_json::from_str(r#"{"version":1,"theme":"fluid-dark"}"#).expect("legacy settings");
    assert!(
        legacy.cleanup_closed_issue_branches,
        "cleanup on close is on unless the user opts out"
    );

    let mut settings = legacy;
    apply_patch(
        &mut settings,
        &GeneralSettingsPatch {
            cleanup_closed_issue_branches: Some(false),
            ..Default::default()
        },
    )
    .expect("valid patch");
    assert!(!settings.cleanup_closed_issue_branches);
    assert!(
        settings.confirm_branch_delete,
        "other settings are untouched"
    );
    let round_trip: GeneralSettings =
        serde_json::from_str(&serde_json::to_string(&settings).expect("serialize"))
            .expect("deserialize");
    assert!(!round_trip.cleanup_closed_issue_branches);
}
