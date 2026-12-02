//! The marketplace's files under `.fluid/`: `plugins.json` (settings) and `plugins/<id>/plugin.json`
//! (installed manifests). Parsing and validation are pure and live in `fluid-core`; this module only
//! touches the filesystem, and every write goes through a temp file so a crash never leaves half a file.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use fluid_core::{
    MarketplaceError, MarketplaceErrorCode, PluginSettings, is_valid_plugin_id,
    parse_plugin_settings, parse_review_tab_manifest, serialize_plugin_settings,
};

use crate::review_tab_plugins::plugins_dir;

pub fn settings_path(workspace_root: &Path) -> PathBuf {
    workspace_root.join(".fluid").join("plugins.json")
}

fn installed_manifest_path(workspace_root: &Path, id: &str) -> PathBuf {
    plugins_dir(workspace_root).join(id).join("plugin.json")
}

fn io_error(context: &str, error: std::io::Error) -> MarketplaceError {
    MarketplaceError::new(MarketplaceErrorCode::Io, format!("{context}: {error}"))
}

/// A missing `plugins.json` is the default: every plugin enabled, no catalog.
pub fn read_plugin_settings(workspace_root: &Path) -> Result<PluginSettings, MarketplaceError> {
    match fs::read_to_string(settings_path(workspace_root)) {
        Ok(text) => parse_plugin_settings(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(PluginSettings::default()),
        Err(error) => Err(io_error("cannot read .fluid/plugins.json", error)),
    }
}

pub fn write_plugin_settings(
    workspace_root: &Path,
    settings: &PluginSettings,
) -> Result<(), MarketplaceError> {
    let text = serialize_plugin_settings(settings)?;
    write_atomic(&settings_path(workspace_root), text.as_bytes())
}

/// Installed plugin id → manifest version. A manifest that no longer validates is left out here;
/// the review-tab catalog reports it, so the marketplace does not hide a broken install silently.
pub fn installed_plugins(
    workspace_root: &Path,
) -> Result<BTreeMap<String, String>, MarketplaceError> {
    let dir = plugins_dir(workspace_root);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(io_error("cannot read .fluid/plugins", error)),
    };
    let mut installed = BTreeMap::new();
    for entry in entries.filter_map(Result::ok) {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if !is_valid_plugin_id(&name) {
            continue;
        }
        let Ok(text) = fs::read_to_string(entry.path().join("plugin.json")) else {
            continue;
        };
        if let Ok(manifest) = parse_review_tab_manifest(&text) {
            installed.insert(name, manifest.version);
        }
    }
    Ok(installed)
}

/// Whether `id` names an installed plugin. An id that is not a safe directory name is never installed.
pub fn is_installed(workspace_root: &Path, id: &str) -> bool {
    is_valid_plugin_id(id) && installed_manifest_path(workspace_root, id).is_file()
}

/// Writes a verified manifest to `.fluid/plugins/<id>/plugin.json`. The caller has checked the
/// checksum and that the manifest matches its catalog entry; this function only refuses unsafe ids.
pub fn install_manifest(
    workspace_root: &Path,
    id: &str,
    text: &str,
) -> Result<(), MarketplaceError> {
    if !is_valid_plugin_id(id) {
        return Err(MarketplaceError::new(
            MarketplaceErrorCode::InvalidManifest,
            format!("plugin id `{id}` is not a safe directory name"),
        ));
    }
    write_atomic(
        &installed_manifest_path(workspace_root, id),
        text.as_bytes(),
    )
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), MarketplaceError> {
    let Some(parent) = path.parent() else {
        return Err(io_error(
            "invalid path",
            std::io::Error::other(path.display().to_string()),
        ));
    };
    fs::create_dir_all(parent).map_err(|error| io_error("cannot create directory", error))?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, bytes).map_err(|error| io_error("cannot write file", error))?;
    fs::rename(&temp, path).map_err(|error| io_error("cannot replace file", error))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{"id":"demo","version":"1.0.0","title":"Demo","kind":"changes","capabilities":["diff:read"]}"#;

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or_default();
            let dir = std::env::temp_dir().join(format!("fluid-store-{tag}-{nanos}"));
            fs::create_dir_all(&dir).expect("mkdir");
            Self(dir)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_missing_settings_file_is_the_default() {
        let root = TempRoot::new("defaults");
        assert_eq!(
            read_plugin_settings(&root.0).expect("defaults"),
            PluginSettings::default()
        );
    }

    #[test]
    fn settings_round_trip_through_the_file() {
        let root = TempRoot::new("settings");
        let mut settings = PluginSettings::default();
        settings.set_enabled("demo", false);
        write_plugin_settings(&root.0, &settings).expect("write");
        assert_eq!(read_plugin_settings(&root.0).expect("read"), settings);
        assert!(!root.0.join(".fluid/plugins.json.tmp").exists());
    }

    #[test]
    fn installed_plugins_skip_unsafe_names_and_invalid_manifests() {
        let root = TempRoot::new("installed");
        install_manifest(&root.0, "demo", MANIFEST).expect("install");
        let broken = plugins_dir(&root.0).join("broken");
        fs::create_dir_all(&broken).expect("mkdir");
        fs::write(broken.join("plugin.json"), "{").expect("write");
        let installed = installed_plugins(&root.0).expect("list");
        assert_eq!(installed.get("demo").map(String::as_str), Some("1.0.0"));
        assert_eq!(installed.len(), 1);
        assert!(is_installed(&root.0, "demo"));
        assert!(!is_installed(&root.0, "broken-missing"));
    }

    #[test]
    fn an_unsafe_id_never_reaches_the_filesystem() {
        let root = TempRoot::new("unsafe");
        assert!(!is_installed(&root.0, "../escape"));
        assert!(install_manifest(&root.0, "../escape", MANIFEST).is_err());
        assert!(!root.0.join(".fluid").exists());
    }
}
