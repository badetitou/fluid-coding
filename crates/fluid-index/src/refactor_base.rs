//! The base side of a review as a Model, without a checkout (ADR-0086 §1).
//!
//! fluid keeps one `IncrementalBuild` per checkout, the head. The base is a git ref, so the changed
//! files' base content (`git show base:path`, `None` for a file the head added) is handed to
//! `IncrementalBuild::model_with_overrides`, which parses only those files.

use std::path::{Path, PathBuf};

use fluid_core::{DiffStatus, FileDiff, GitError, parse_unified_diff};

use crate::git;

/// Base content of one changed file: `None` when the base does not have it.
pub type Override = (PathBuf, Option<Vec<u8>>);

/// The working tree against `base`, without rename detection: a moved file is a deletion plus an
/// addition, which is what the overrides need (old path with its content, new path absent) and what
/// review marks key on (ADR-0065).
pub(crate) fn changed_files(root: &Path, base: &str) -> Result<Vec<FileDiff>, GitError> {
    let patch = git::text_lossy(
        root,
        &[
            "diff",
            base,
            "--no-renames",
            "--no-color",
            "--no-ext-diff",
            "-U0",
        ],
    )?;
    Ok(parse_unified_diff(&patch, ""))
}

/// The overrides for `files`: base content from `git show <base>:<path>`.
pub(crate) fn overrides(
    root: &Path,
    base: &str,
    files: &[FileDiff],
) -> Result<Vec<Override>, GitError> {
    files
        .iter()
        .map(|file| {
            let path = file.path.trim_start_matches('/');
            let content = match file.status {
                DiffStatus::Added => None,
                DiffStatus::Modified | DiffStatus::Deleted => Some(show(root, base, path)?),
            };
            Ok((PathBuf::from(path), content))
        })
        .collect()
}

fn show(root: &Path, base: &str, path: &str) -> Result<Vec<u8>, GitError> {
    let spec = format!("{base}:{path}");
    let output = git::exec(None, root, &["show", &spec], &[])?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(GitError::Failed {
            args: format!("show {base}:{path}"),
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            stdout: String::new(),
        })
    }
}
