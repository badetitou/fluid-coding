//! Reads review-tab plugin manifests from `.fluid/plugins/<dir>/plugin.json`. Parsing and
//! validation are pure and live in `fluid-core`; this module only touches the filesystem.

use std::{
    collections::BTreeSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use fluid_core::ReviewTabPluginFile;

/// A manifest larger than this is refused unread: it is a small JSON file, not a payload.
pub const MAX_PLUGIN_MANIFEST_BYTES: u64 = 64 * 1024;

pub fn plugins_dir(workspace_root: &Path) -> PathBuf {
    workspace_root.join(".fluid").join("plugins")
}

fn read_manifest(path: &Path) -> Result<String, String> {
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut text = String::new();
    file.take(MAX_PLUGIN_MANIFEST_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|error| error.to_string())?;
    if text.len() as u64 > MAX_PLUGIN_MANIFEST_BYTES {
        return Err(format!(
            "manifest is larger than {MAX_PLUGIN_MANIFEST_BYTES} bytes"
        ));
    }
    Ok(text)
}

/// Every `plugin.json` directly under a `.fluid/plugins/` subdirectory, sorted by path so the tab
/// order is stable. A missing plugins directory is not an error: the project has no plugins.
pub fn read_review_tab_plugins(workspace_root: &Path) -> Vec<ReviewTabPluginFile> {
    read_review_tab_plugins_except(workspace_root, &BTreeSet::new())
}

/// As [`read_review_tab_plugins`], but skips the plugin directories named in `disabled`: a plugin the
/// user switched off is not read at all, so it cannot add a tab or an error.
pub fn read_review_tab_plugins_except(
    workspace_root: &Path,
    disabled: &BTreeSet<String>,
) -> Vec<ReviewTabPluginFile> {
    let dir = plugins_dir(workspace_root);
    let shown = |path: &Path| {
        path.strip_prefix(workspace_root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    };
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            return vec![ReviewTabPluginFile {
                path: shown(&dir),
                contents: Err(error.to_string()),
            }];
        }
    };
    let mut manifests: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_none_or(|name| !disabled.contains(name))
        })
        .map(|entry| entry.path().join("plugin.json"))
        .filter(|path| path.is_file())
        .collect();
    manifests.sort();
    manifests
        .iter()
        .map(|path| ReviewTabPluginFile {
            path: shown(path),
            contents: read_manifest(path),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or_default();
            let dir = std::env::temp_dir().join(format!("fluid-plugins-{tag}-{nanos}"));
            fs::create_dir_all(&dir).expect("mkdir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write(root: &Path, dir: &str, text: &str) {
        let dir = plugins_dir(root).join(dir);
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join("plugin.json"), text).expect("write");
    }

    #[test]
    fn no_plugins_directory_means_no_plugins() {
        let root = TempRoot::new("none");
        assert!(read_review_tab_plugins(root.path()).is_empty());
    }

    #[test]
    fn reads_each_plugin_json_sorted_and_relative() {
        let root = TempRoot::new("sorted");
        write(root.path(), "zeta", "{}");
        write(root.path(), "alpha", "{\"id\":\"a\"}");
        fs::create_dir_all(plugins_dir(root.path()).join("empty")).expect("mkdir");
        fs::write(plugins_dir(root.path()).join("stray.json"), "{}").expect("write");
        let files = read_review_tab_plugins(root.path());
        let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                ".fluid/plugins/alpha/plugin.json",
                ".fluid/plugins/zeta/plugin.json"
            ]
        );
        assert_eq!(files[0].contents, Ok("{\"id\":\"a\"}".to_string()));
    }

    #[test]
    fn an_oversized_manifest_is_refused_unread() {
        let root = TempRoot::new("big");
        let huge = " ".repeat(MAX_PLUGIN_MANIFEST_BYTES as usize + 1);
        write(root.path(), "big", &huge);
        let files = read_review_tab_plugins(root.path());
        assert!(
            files[0]
                .contents
                .as_ref()
                .is_err_and(|e| e.contains("larger"))
        );
    }
}
