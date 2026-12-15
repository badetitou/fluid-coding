use std::{
    collections::BTreeMap,
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

use super::{
    model::{ChangesViewMode, GeneralSettings, RailPosition},
    store::{read, write},
    view::settings_path_in,
};

fn temp_home() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "fluid-settings-store-{nanos}-{}",
        std::process::id()
    ));
    fs::create_dir_all(&path).expect("temp home");
    path
}

#[test]
fn missing_and_invalid_files_fall_back_to_defaults() {
    let home = temp_home();
    let path = settings_path_in(&home);
    fs::create_dir_all(path.parent().expect("parent")).expect("state dir");
    assert_eq!(read(&path), GeneralSettings::default());

    fs::write(&path, "{not json").expect("invalid file");
    assert_eq!(read(&path), GeneralSettings::default());

    fs::write(&path, r#"{"version":2,"selected":"codex"}"#).expect("wrong version");
    assert_eq!(read(&path), GeneralSettings::default());

    fs::write(&path, r#"{"version":1,"defaultAgent":"not an id!"}"#).expect("invalid id");
    assert_eq!(read(&path), GeneralSettings::default());

    fs::write(&path, r#"{"version":1,"theme":"unknown"}"#).expect("unknown theme");
    assert_eq!(read(&path), GeneralSettings::default());

    fs::write(&path, r#"{"version":1,"selected":"codex"}"#).expect("legacy config without theme");
    assert_eq!(read(&path).theme, "fluid-dark");
    assert_eq!(read(&path).rail_position, RailPosition::Left);
    fs::remove_dir_all(home).expect("cleanup");
}

#[test]
fn write_creates_the_home_and_round_trips() {
    let home = temp_home();
    let nested = home.join("nested");
    let path = settings_path_in(&nested);
    let settings = GeneralSettings {
        version: 1,
        default_agent: Some("claude-code".into()),
        legacy_selected: None,
        commands: BTreeMap::from([
            ("opencode".into(), "opencode acp --log-level DEBUG".into()),
            ("claude".into(), "claude-agent-acp".into()),
        ]),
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
    write(&path, &settings).expect("write");
    assert!(path.is_file());
    assert_eq!(read(&path), settings);
    let text = fs::read_to_string(&path).expect("text");
    assert!(!text.contains("tmp"));
    assert!(
        !text.contains("token") && !text.contains("secret"),
        "no secrets stored"
    );
    fs::remove_dir_all(home).expect("cleanup");
}
