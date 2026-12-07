//! The review progress file store (ADR-0065): `.fluid-coding/reviews/<key>.json` in the project root,
//! written atomically, with a content hash of the reviewed files. The pure rules are in
//! `fluid_core::review_state`; this module only reads and writes.

use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use fluid_core::{
    CurrentHashes, REVIEW_STATE_VERSION, ReviewKey, StoredState, validate_relative_path,
};
use sha2::{Digest, Sha256};

use crate::git;

#[derive(Debug, thiserror::Error)]
pub enum ReviewStateError {
    /// The file has a newer `version`; it is left untouched and never rewritten.
    #[error("review state file `{path}` has version {version}, newer than {REVIEW_STATE_VERSION}")]
    Unsupported { path: String, version: u64 },
    #[error("review state: {0}")]
    Io(String),
    #[error("review state: {0}")]
    Git(#[from] fluid_core::GitError),
}

/// A state read from disk; `recovered` is set when an unreadable file was set aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    pub state: StoredState,
    pub recovered: bool,
}

/// Lowercase hex sha256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// `<project_root>/.fluid-coding/reviews/<sha256 of project NUL repo NUL base NUL branch>.json`.
pub fn state_file(project_root: &Path, key: &ReviewKey) -> PathBuf {
    project_root
        .join(".fluid-coding/reviews")
        .join(format!("{}.json", sha256_hex(key.joined().as_bytes())))
}

fn io(path: &Path, error: impl std::fmt::Display) -> ReviewStateError {
    ReviewStateError::Io(format!("{}: {error}", path.display()))
}

/// Reads the state of `key`. No file is an empty state. A file that is not JSON, not a v1 state or
/// that holds another key is renamed to `<name>.corrupt-<unix_seconds>` with a warning and the state
/// starts empty (`recovered`). A newer version is refused and left alone.
pub fn load(
    project_root: &Path,
    key: &ReviewKey,
    unix_seconds: u64,
) -> Result<Loaded, ReviewStateError> {
    let path = state_file(project_root, key);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Loaded {
                state: StoredState::empty(key.clone()),
                recovered: false,
            });
        }
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
            return set_aside(&path, key, unix_seconds, &error.to_string());
        }
        Err(error) => return Err(io(&path, error)),
    };
    let value: Option<serde_json::Value> = serde_json::from_str(&text).ok();
    let version = value
        .as_ref()
        .and_then(|value| value.get("version"))
        .and_then(serde_json::Value::as_u64);
    if let Some(version) = version.filter(|version| *version > u64::from(REVIEW_STATE_VERSION)) {
        return Err(ReviewStateError::Unsupported {
            path: path.display().to_string(),
            version,
        });
    }
    match serde_json::from_str::<StoredState>(&text) {
        Ok(state) if state.version == REVIEW_STATE_VERSION && state.key == *key => Ok(Loaded {
            state,
            recovered: false,
        }),
        Ok(_) => set_aside(&path, key, unix_seconds, "version or key mismatch"),
        Err(error) => set_aside(&path, key, unix_seconds, &error.to_string()),
    }
}

fn set_aside(
    path: &Path,
    key: &ReviewKey,
    unix_seconds: u64,
    why: &str,
) -> Result<Loaded, ReviewStateError> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let aside = path.with_file_name(format!("{name}.corrupt-{unix_seconds}"));
    fs::rename(path, &aside).map_err(|error| io(path, error))?;
    tracing::warn!(file = %path.display(), moved_to = %aside.display(), why, "review state unreadable, set aside");
    Ok(Loaded {
        state: StoredState::empty(key.clone()),
        recovered: true,
    })
}

/// Writes the state of `state.key` atomically (temp file, fsync, rename).
pub fn save(project_root: &Path, state: &StoredState) -> Result<(), ReviewStateError> {
    let path = state_file(project_root, &state.key);
    let text = serde_json::to_string_pretty(state).map_err(|error| io(&path, error))?;
    atomic_write(&path, &text).map_err(|error| io(&path, error))
}

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub(crate) fn atomic_write(target: &Path, text: &str) -> std::io::Result<()> {
    let dir = target
        .parent()
        .ok_or_else(|| std::io::Error::other("no parent directory"))?;
    fs::create_dir_all(dir)?;
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    // Unique per process and per call, so concurrent writers never share a temp file.
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!(".{name}.{}.{seq}.tmp", std::process::id()));
    let result = (|| {
        let mut file = File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temp, target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result?;
    if let Ok(handle) = File::open(dir) {
        let _ = handle.sync_all();
    }
    Ok(())
}

/// The files that differ between `base` and the working tree of `review_root` (committed, staged,
/// unstaged and untracked), with the sha256 of each file's raw bytes; `None` for a deleted file.
/// Renames are reported as a delete plus an add.
pub fn change_set(review_root: &Path, base: &str) -> Result<CurrentHashes, ReviewStateError> {
    let diff = ["diff", "--name-only", "--no-renames", "-z", base, "--"];
    let others = ["ls-files", "--others", "--exclude-standard", "-z"];
    let mut files = CurrentHashes::new();
    for output in [
        git::text(review_root, &diff)?,
        git::text(review_root, &others)?,
    ] {
        for path in output.split('\0').filter(|path| !path.is_empty()) {
            if let Err(error) = validate_relative_path(path, false, "changed.path") {
                tracing::warn!(path, %error, "review state: skipped changed path");
                continue;
            }
            // The harness's own caches and worktrees are not part of the change.
            if path.starts_with(".fluid-coding/") {
                continue;
            }
            if let Some(hash) = hash_file(&review_root.join(path)) {
                files.insert(path.to_string(), hash);
            }
        }
    }
    Ok(files)
}

/// `Some(None)` for a deleted file, `Some(Some(hash))` otherwise. A path that is not a readable file
/// (a directory or gitlink, a permission error) is `None`: it is skipped with a warning, never read as
/// deleted.
fn hash_file(path: &Path) -> Option<Option<String>> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Some(None),
        Err(error) => {
            tracing::warn!(file = %path.display(), %error, "review state: file skipped");
            return None;
        }
        Ok(meta) if meta.is_dir() => {
            tracing::warn!(file = %path.display(), "review state: not a file, skipped");
            return None;
        }
        Ok(_) => {}
    }
    match fs::read(path) {
        Ok(bytes) => Some(Some(sha256_hex(&bytes))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(None),
        Err(error) => {
            tracing::warn!(file = %path.display(), %error, "review state: file skipped");
            None
        }
    }
}

/// The commit `HEAD` of `review_root`, when it has one.
pub fn head_commit(review_root: &Path) -> Option<String> {
    git::line(review_root, &["rev-parse", "HEAD"])
        .inspect_err(|error| tracing::warn!(%error, "review state: no head commit"))
        .ok()
        .flatten()
}

#[cfg(test)]
#[path = "review_state_tests.rs"]
mod tests;
