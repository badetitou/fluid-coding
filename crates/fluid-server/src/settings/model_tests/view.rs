use super::*;

#[test]
fn config_round_trips_and_rejects_invalid_files() {
    let home = temp_dir("roundtrip");
    let path = settings_path_in(&home);
    assert_eq!(path.file_name().unwrap(), GENERAL_SETTINGS_FILE);

    let settings = GeneralSettings {
        version: 1,
        default_agent: Some("codex".into()),
        legacy_selected: None,
        commands: BTreeMap::from([("opencode".into(), "opencode --cwd .".into())]),
        theme: "badetitou-light".into(),
        rail_position: RailPosition::Right,
        session_tracing: true,
        capture_content: Default::default(),
        legacy_capture_content: None,
        confirm_branch_delete: true,
        cleanup_closed_issue_branches: true,
        changes_view_mode: ChangesViewMode::Tree,
        forge_plugins: Default::default(),
        model_choices: BTreeMap::new(),
    };
    let text = serde_json::to_string(&settings).expect("serialize");
    let parsed: GeneralSettings = serde_json::from_str(&text).expect("parse");
    assert_eq!(parsed, settings);

    assert_eq!(sanitize(parsed.clone()), Some(settings.clone()));
    assert_eq!(
        sanitize(GeneralSettings {
            version: 2,
            ..settings.clone()
        }),
        None
    );
    assert_eq!(
        sanitize(GeneralSettings {
            default_agent: Some("not an id!".into()),
            ..settings.clone()
        }),
        None
    );
    assert_eq!(
        sanitize(GeneralSettings {
            commands: BTreeMap::from([("other".into(), "other".into())]),
            ..settings.clone()
        }),
        None
    );
    assert_eq!(
        sanitize(GeneralSettings {
            theme: "not-a-theme".into(),
            ..settings.clone()
        }),
        None
    );
    fs::remove_dir_all(home).expect("cleanup");
}

#[test]
fn settings_home_prefers_the_user_home_over_the_workspace() {
    let override_home = Path::new("override-home");
    let user_home = Path::new("user-home");
    let workspace = Path::new("project");

    assert_eq!(
        resolve_home(
            Some(override_home.as_os_str()),
            Some(user_home.as_os_str()),
            Some(workspace.as_os_str()),
        ),
        override_home
    );
    // The installed macOS app has no FLUID_CODING_HOME and starts in a read-only `/`.
    assert_eq!(
        resolve_home(
            None,
            Some(user_home.as_os_str()),
            Some(workspace.as_os_str())
        ),
        user_home
    );
    assert_eq!(
        resolve_home(None, None, Some(workspace.as_os_str())),
        workspace.join(".fluid-home")
    );
    assert_eq!(
        resolve_home(None, None, None),
        PathBuf::from("./.fluid-home")
    );

    let path = settings_path_in(user_home);
    assert_eq!(
        path,
        user_home.join(".fluid-coding").join(GENERAL_SETTINGS_FILE)
    );
}

#[cfg(unix)]
#[test]
fn find_executable_uses_the_first_matching_executable_file() {
    let root = temp_dir("path");
    let first = root.join("first");
    let second = root.join("second");
    fs::create_dir_all(&first).expect("first dir");
    fs::create_dir_all(&second).expect("second dir");
    make_executable(&second.join("codex"));
    let path = [first.as_path(), second.as_path()]
        .iter()
        .map(|dir| dir.as_os_str())
        .collect::<Vec<&OsStr>>();
    let joined = std::env::join_paths(path).expect("PATH");

    assert_eq!(
        find_executable(Some(joined.as_os_str()), "codex"),
        Some(second.join("codex"))
    );
    assert_eq!(find_executable(Some(joined.as_os_str()), "claude"), None);
    assert_eq!(find_executable(None, "codex"), None);

    fs::create_dir_all(first.join("opencode")).expect("directory named like a program");
    assert_eq!(find_executable(Some(joined.as_os_str()), "opencode"), None);

    fs::write(second.join("copilot"), "#!/bin/sh\n").expect("non-executable");
    assert_eq!(find_executable(Some(joined.as_os_str()), "copilot"), None);

    make_executable(&second.join("claude"));
    let direct = second.join("claude").to_string_lossy().into_owned();
    assert_eq!(find_executable(None, &direct), Some(second.join("claude")));
    fs::remove_dir_all(root).expect("cleanup");
}

#[cfg(not(unix))]
#[test]
fn find_executable_uses_the_first_matching_file() {
    let root = temp_dir("path");
    let dir = root.join("bin");
    fs::create_dir_all(&dir).expect("bin");
    fs::write(dir.join("codex"), "program").expect("program");
    let path = std::env::join_paths([dir.as_os_str()]).expect("PATH");
    assert_eq!(
        find_executable(Some(path.as_os_str()), "codex"),
        Some(dir.join("codex"))
    );
    assert_eq!(find_executable(Some(path.as_os_str()), "claude"), None);
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn view_reports_detection_overrides_and_effective_command() {
    let settings = GeneralSettings {
        version: 1,
        default_agent: Some("opencode".into()),
        legacy_selected: None,
        commands: BTreeMap::from([("opencode".into(), "opencode --print".into())]),
        theme: "solarized-light".into(),
        rail_position: RailPosition::Right,
        session_tracing: true,
        capture_content: Default::default(),
        legacy_capture_content: None,
        confirm_branch_delete: true,
        cleanup_closed_issue_branches: true,
        changes_view_mode: ChangesViewMode::Tree,
        forge_plugins: Default::default(),
        model_choices: BTreeMap::new(),
    };
    let unchanged = view(&GeneralSettings::default(), None, &ModelCatalog::new());
    assert_eq!(unchanged.providers.len(), PROVIDERS.len());
    assert_eq!(unchanged.effective_command, DEFAULT_EFFECTIVE_COMMAND);
    assert_eq!(unchanged.theme, DEFAULT_THEME);
    assert!(
        unchanged
            .providers
            .iter()
            .all(|provider| !provider.detected)
    );
    assert!(
        unchanged
            .providers
            .iter()
            .all(|provider| provider.path.is_none())
    );
    assert!(
        unchanged
            .providers
            .iter()
            .all(|provider| provider.source == DetectionSource::Default)
    );

    let root = temp_dir("view");
    let dir = root.join("bin");
    fs::create_dir_all(&dir).expect("bin");
    #[cfg(unix)]
    make_executable(&dir.join("opencode"));
    #[cfg(not(unix))]
    fs::write(dir.join("opencode"), "program").expect("program");
    let path = std::env::join_paths([dir.as_os_str()]).expect("PATH");

    let rendered = view(&settings, Some(path.as_os_str()), &ModelCatalog::new());
    let opencode = rendered
        .providers
        .iter()
        .find(|provider| provider.id == "opencode")
        .expect("provider");
    assert_eq!(opencode.label, "opencode");
    assert_eq!(opencode.command, "opencode --print");
    assert_eq!(opencode.source, DetectionSource::Override);
    assert!(opencode.detected);
    assert_eq!(
        opencode.path.as_deref(),
        Some(dir.join("opencode").to_string_lossy().as_ref())
    );
    assert_eq!(rendered.default_agent.as_deref(), Some("opencode"));
    assert_eq!(rendered.selected.as_deref(), Some("opencode"));
    assert_eq!(rendered.effective_command, "opencode --print");
    assert_eq!(rendered.changes_view_mode, ChangesViewMode::Tree);
    assert_eq!(rendered.theme, "solarized-light");

    let selected_default = view(
        &GeneralSettings {
            default_agent: Some("claude-code".into()),
            theme: DEFAULT_THEME.into(),
            ..GeneralSettings::default()
        },
        None,
        &ModelCatalog::new(),
    );
    assert_eq!(selected_default.effective_command, "claude-agent-acp");
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn providers_show_their_acp_command_models_and_install_hint() {
    let catalog = ModelCatalog::from([(
        "opencode".to_string(),
        vec!["ollama/qwen3.6".into(), "opencode/big-pickle".into()],
    )]);
    let rendered = view(&GeneralSettings::default(), None, &catalog);
    let find = |id: &str| {
        rendered
            .providers
            .iter()
            .find(|provider| provider.id == id)
            .expect("provider")
    };
    assert!(rendered.providers.iter().all(|p| p.id != "ollama"));
    let opencode = find("opencode");
    assert_eq!(opencode.command, "opencode acp");
    assert_eq!(opencode.models, ["ollama/qwen3.6", "opencode/big-pickle"]);
    assert!(opencode.takes_model && opencode.models_installed);
    assert_eq!(opencode.install_hint, None);
    let claude = find("claude");
    assert_eq!(claude.command, "claude-agent-acp");
    assert_eq!(
        claude.install_hint.as_deref(),
        Some("npm i -g @agentclientprotocol/claude-agent-acp")
    );
    assert_eq!(
        find("codex").install_hint.as_deref(),
        Some("npm i -g @agentclientprotocol/codex-acp")
    );
    assert_eq!(find("dsh").command, "dsh --profile acp");
    assert!(!find("codex").takes_model);
}
