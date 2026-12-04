//! What git says about a checkout, to feed `IncrementalBuild::update_paths` (ADR-0063 R3).
//!
//! `update_paths` needs every path that changed since the previous update, not since `HEAD`. A
//! file edited, then reverted, is clean in `git status` yet differs from what the Model read. So
//! the caller keeps the dirty set of the last update and passes the union of both; a moved `HEAD`
//! (checkout, commit, pull) falls back to a full `update`.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use fluid_core::CheckoutState;

use crate::git;

/// The git state of `root`, or `None` when `root` is not a git checkout or git failed.
pub(crate) fn read(root: &Path) -> Option<CheckoutState> {
    let warn = |error: fluid_core::GitError| {
        tracing::warn!(root = %root.display(), %error, "git state unavailable; the Model will do a full update");
    };
    let head = git::text(root, &["rev-parse", "HEAD"])
        .inspect_err(|error| warn(error.clone()))
        .ok()?;
    // File names are not text to validate: a non-UTF-8 name must not stop dirty tracking.
    let status = git::text_lossy(
        root,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )
    .inspect_err(|error| warn(error.clone()))
    .ok()?;
    Some(CheckoutState {
        head: head.trim().to_string(),
        dirty: parse_status(&status),
    })
}

/// Parses `status --porcelain=v1 -z`: `XY path\0`, and for a rename or copy `XY new\0old\0`.
pub(crate) fn parse_status(raw: &str) -> BTreeSet<PathBuf> {
    let mut paths = BTreeSet::new();
    let mut entries = raw.split('\0').filter(|entry| !entry.is_empty());
    while let Some(entry) = entries.next() {
        let Some(path) = entry.get(3..) else { continue };
        paths.insert(PathBuf::from(path));
        if matches!(entry.as_bytes().first(), Some(b'R' | b'C'))
            && let Some(old) = entries.next()
        {
            paths.insert(PathBuf::from(old));
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::parse_status;
    use std::path::PathBuf;

    /// Linux only: macOS file systems refuse a name that is not valid UTF-8.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_non_utf8_file_name_does_not_stop_dirty_tracking() {
        use std::{ffi::OsStr, os::unix::ffi::OsStrExt, process::Command};
        let dir = std::env::temp_dir().join(format!("fluid-model-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let run = |args: &[&str]| {
            let status = Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(args)
                .status()
                .expect("git");
            assert!(status.success(), "git {args:?}");
        };
        run(&["init", "-q", "-b", "main"]);
        run(&["commit", "-q", "--allow-empty", "-m", "init"]);
        std::fs::write(dir.join(OsStr::from_bytes(b"caf\xe9.txt")), "x").expect("write");
        std::fs::write(dir.join("plain.txt"), "x").expect("write");
        let state = super::read(&dir).expect("state despite the file name");
        assert!(state.dirty.contains(&PathBuf::from("plain.txt")));
        assert_eq!(state.dirty.len(), 2, "{:?}", state.dirty);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_modified_untracked_and_renamed_entries() {
        let raw = " M src/a.rs\0?? src/new file.rs\0R  src/b.rs\0src/old.rs\0";
        let paths: Vec<PathBuf> = parse_status(raw).into_iter().collect();
        assert_eq!(
            paths,
            vec![
                PathBuf::from("src/a.rs"),
                PathBuf::from("src/b.rs"),
                PathBuf::from("src/new file.rs"),
                PathBuf::from("src/old.rs"),
            ]
        );
    }
}
