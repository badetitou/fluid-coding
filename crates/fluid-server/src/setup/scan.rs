//! Deterministic, bounded filesystem scan. No writes and no process spawning.

use std::{
    fs,
    path::{Path, PathBuf},
};

use fluid_core::{SetupError, is_language_file_name};

const MAX_DEPTH: usize = 4;
const MAX_ENTRIES: usize = 2_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetupScan {
    /// Relative checkout roots; `.` means the scanned directory is one repository.
    pub(crate) checkouts: Vec<String>,
    /// Relative file paths used only to derive languages.
    pub(crate) files: Vec<String>,
}

/// Expand `~`, require an existing directory and reject traversal before any write.
pub(crate) fn resolve_root(text: &str) -> Result<PathBuf, SetupError> {
    fluid_core::validate_root_text(text)?;
    let value = text.trim();
    let expanded = if value == "~" {
        home_dir()?
    } else if let Some(rest) = value.strip_prefix("~/") {
        home_dir()?.join(rest)
    } else {
        PathBuf::from(value)
    };
    let absolute = if expanded.is_absolute() {
        expanded
    } else {
        std::env::current_dir().map_err(io_error)?.join(expanded)
    };
    if absolute.is_dir() {
        Ok(absolute)
    } else {
        Err(SetupError::InvalidPath {
            field: "root",
            value: text.to_string(),
        })
    }
}

fn home_dir() -> Result<PathBuf, SetupError> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or(SetupError::Blank("HOME"))
}

fn io_error(error: std::io::Error) -> SetupError {
    SetupError::InvalidPath {
        field: "root",
        value: error.to_string(),
    }
}

pub(crate) fn scan(root: &Path) -> Result<SetupScan, SetupError> {
    let mut files = Vec::new();
    let mut checkouts = Vec::new();
    walk(root, root, 0, &mut files, &mut checkouts)?;
    checkouts.sort();
    checkouts.dedup();
    files.sort();
    files.dedup();
    if checkouts.is_empty() {
        checkouts.push(".".to_string());
    }
    Ok(SetupScan { checkouts, files })
}

fn walk(
    root: &Path,
    dir: &Path,
    depth: usize,
    files: &mut Vec<String>,
    checkouts: &mut Vec<String>,
) -> Result<(), SetupError> {
    if depth > MAX_DEPTH || files.len() >= MAX_ENTRIES {
        return Ok(());
    }
    let entries = fs::read_dir(dir).map_err(io_error)?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        if name == ".git" {
            let relative = relative(root, dir);
            checkouts.push(if relative.is_empty() {
                ".".to_string()
            } else {
                relative
            });
            continue;
        }
        let kind = match entry.file_type() {
            Ok(kind) => kind,
            Err(_) => continue,
        };
        if kind.is_file() {
            if is_interesting(&name) {
                if let Some(relative) = relative_path(root, &path) {
                    files.push(relative);
                }
            }
        } else if kind.is_dir() && is_walkable(&name) {
            walk(root, &path, depth + 1, files, checkouts)?;
        }
    }
    Ok(())
}

fn is_walkable(name: &str) -> bool {
    !matches!(
        name,
        "node_modules" | "target" | "dist" | ".fluid-coding" | ".fluid-home" | ".git"
    )
}

fn is_interesting(name: &str) -> bool {
    // Language ids, extensions and markers come from model-detect through fluid-core; this
    // adapter only adds documentation files and never maintains its own language table.
    is_language_file_name(name) || matches!(name, "README.md" | "readme.md")
}

/// Slash-separated path relative to the scan root; `None` for anything outside it.
fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let parts = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>();
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn relative(root: &Path, dir: &Path) -> String {
    relative_path(root, dir).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_finds_a_root_checkout_and_real_markers() {
        let base = std::env::temp_dir().join(format!("fluid-scan-{}", std::process::id()));
        let root = base.join("project");
        fs::create_dir_all(root.join(".git")).expect("git dir");
        fs::create_dir_all(root.join("apps/web")).expect("web dir");
        fs::write(root.join("package.json"), "{}").expect("package.json");
        fs::write(root.join("apps/web/main.ts"), "export const x = 1;").expect("source");
        let found = scan(&root).expect("scan");
        assert_eq!(found.checkouts, ["."]);
        assert!(found.files.iter().any(|file| file == "package.json"));
        assert!(found.files.iter().any(|file| file == "apps/web/main.ts"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn scan_finds_rust_markers() {
        let base = std::env::temp_dir().join(format!("fluid-scan-rust-{}", std::process::id()));
        let root = base.join("project");
        fs::create_dir_all(root.join("src")).expect("src dir");
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"demo\"\n").expect("Cargo.toml");
        fs::write(root.join("src/lib.rs"), "pub fn hello() {}\n").expect("source");
        let found = scan(&root).expect("scan");
        assert!(found.files.iter().any(|file| file == "Cargo.toml"));
        assert!(found.files.iter().any(|file| file == "src/lib.rs"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn scan_lists_each_nested_checkout() {
        let base = std::env::temp_dir().join(format!("fluid-scan-multi-{}", std::process::id()));
        let root = base.join("workspace");
        fs::create_dir_all(root.join("apps/web/.git")).expect("web git");
        fs::create_dir_all(root.join("crates/core/.git")).expect("core git");
        let found = scan(&root).expect("scan");
        assert_eq!(found.checkouts, ["apps/web", "crates/core"]);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_root_rejects_missing_and_traversal_paths() {
        assert!(resolve_root("/definitely/not/a/fluid/project").is_err());
        assert!(resolve_root("/tmp/../etc").is_err());
    }
}
