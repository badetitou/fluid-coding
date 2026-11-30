use super::*;

#[test]
fn config_round_trips_and_rejects_invalid_files() {
    let home = temp_dir("roundtrip");
    let path = settings_path_in(&home);
    assert_eq!(path.file_name().unwrap(), GENERAL_SETTINGS_FILE);

    let settings = GeneralSettings {
        version: 1,
        selected: Some("codex".into()),
        commands: BTreeMap::from([("opencode".into(), "opencode --cwd .".into())]),
        theme: "badetitou-light".into(),
        rail_position: RailPosition::Right,
        session_tracing: true,
        capture_gen_ai_content: false,
        confirm_branch_delete: true,
        changes_view_mode: ChangesViewMode::Tree,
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
            selected: Some("mystery".into()),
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
        selected: Some("opencode".into()),
        commands: BTreeMap::from([("opencode".into(), "opencode --print".into())]),
        theme: "solarized-light".into(),
        rail_position: RailPosition::Right,
        session_tracing: true,
        capture_gen_ai_content: false,
        confirm_branch_delete: true,
        changes_view_mode: ChangesViewMode::Tree,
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
    assert_eq!(rendered.selected.as_deref(), Some("opencode"));
    assert_eq!(rendered.effective_command, "opencode --print");
    assert_eq!(rendered.changes_view_mode, ChangesViewMode::Tree);
    assert_eq!(rendered.theme, "solarized-light");

    let selected_default = view(
        &GeneralSettings {
            selected: Some("claude".into()),
            theme: DEFAULT_THEME.into(),
            ..GeneralSettings::default()
        },
        None,
        &ModelCatalog::new(),
    );
    assert_eq!(
        selected_default.effective_command,
        "claude -p --output-format json"
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn ollama_proposes_installed_models_and_never_guesses_one() {
    assert_eq!(provider_label("ollama"), Some("Ollama"));
    let settings = GeneralSettings {
        selected: Some("ollama".into()),
        ..GeneralSettings::default()
    };
    // No saved command and no installed models: the agent must refuse, not guess a model name.
    assert_eq!(selected_command(&settings), None);
    let empty_catalog = ModelCatalog::new();
    assert_eq!(
        selected_command_with_models(&settings, &empty_catalog),
        None
    );
    let honest_view = view(&settings, None, &empty_catalog);
    assert_eq!(honest_view.effective_command, "Ollama: no installed model");

    let catalog = ModelCatalog::from([(
        "ollama".to_string(),
        vec!["llama3:latest".into(), "qwen2.5-coder:7b".into()],
    )]);
    // The first installed model is the proposed default until a choice is saved.
    assert_eq!(
        selected_command_with_models(&settings, &catalog),
        Some(("ollama".into(), "ollama run llama3:latest".into()))
    );
    let rendered = view(&settings, None, &catalog);
    let ollama = rendered
        .providers
        .iter()
        .find(|provider| provider.id == "ollama")
        .expect("ollama provider");
    assert_eq!(ollama.models, ["llama3:latest", "qwen2.5-coder:7b"]);
    assert_eq!(ollama.model_command.as_deref(), Some("ollama run {model}"));
    assert_eq!(ollama.command, "ollama run llama3:latest");
    assert_eq!(ollama.source, DetectionSource::Default);
    assert_eq!(rendered.effective_command, "ollama run llama3:latest");

    // Saving a choice persists it as a command override, which wins over the catalog.
    let with_model = GeneralSettings {
        commands: BTreeMap::from([("ollama".into(), "ollama run qwen2.5-coder:7b".into())]),
        ..settings
    };
    assert_eq!(
        selected_command(&with_model),
        Some(("ollama".into(), "ollama run qwen2.5-coder:7b".into()))
    );
    let saved = view(&with_model, None, &catalog);
    let ollama = saved
        .providers
        .iter()
        .find(|provider| provider.id == "ollama")
        .expect("ollama provider");
    assert_eq!(ollama.source, DetectionSource::Override);
    assert_eq!(saved.effective_command, "ollama run qwen2.5-coder:7b");
}
