pub(super) use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) use crate::settings::{
    model::{
        DEFAULT_EFFECTIVE_COMMAND, DEFAULT_THEME, DetectionSource, GENERAL_SETTINGS_FILE,
        GeneralSettings, GeneralSettingsPatch, ModelCatalog, PROVIDERS, RailPosition, THEMES,
        apply_patch, find_executable, is_known_theme, provider_label, sanitize, selected_command,
        selected_command_with_models,
    },
    view::{resolve_home, settings_path_in, view},
};

pub(super) fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "fluid-settings-{label}-{nanos}-{}",
        std::process::id()
    ));
    fs::create_dir_all(&path).expect("temp dir");
    path
}

#[cfg(unix)]
pub(super) fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, "#!/bin/sh\n").expect("program");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable");
}

mod model;
mod view;
