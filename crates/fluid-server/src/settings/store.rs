//! File-backed storage for machine-level settings. Missing or invalid files fall back to defaults.

use std::{
    fs, io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use super::model::{GENERAL_SETTINGS_FILE, GeneralSettings, SettingsError, sanitize};

/// Name the path in I/O failures so a read-only or missing directory is diagnosable from the API.
fn io_error(path: &Path, error: &io::Error) -> SettingsError {
    SettingsError::Io(format!("{}: {error}", path.display()))
}

pub fn read(path: &Path) -> GeneralSettings {
    let Ok(text) = fs::read_to_string(path) else {
        return GeneralSettings::default();
    };
    serde_json::from_str::<GeneralSettings>(&text)
        .ok()
        .and_then(sanitize)
        .unwrap_or_default()
}

/// Writes via a temp file in the same directory, then renames: readers never see a partial file.
pub fn write(path: &Path, settings: &GeneralSettings) -> Result<(), SettingsError> {
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|error| io_error(parent, &error))?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| GENERAL_SETTINGS_FILE.to_string());
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = parent.join(format!(".{name}.{}.{nanos}.tmp", std::process::id()));
    let encoded = serde_json::to_string_pretty(settings)
        .map_err(|error| SettingsError::Io(error.to_string()))?;
    if let Err(error) = fs::write(&temp, encoded) {
        let _ = fs::remove_file(&temp);
        return Err(io_error(&temp, &error));
    }
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(io_error(path, &error));
    }
    Ok(())
}
