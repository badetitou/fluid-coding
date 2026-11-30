//! The client file methods (`fs/read_text_file`, `fs/write_text_file`), served inside the run's
//! working directory only. Every path is canonicalized first, so `..` and a symlink that leads out
//! are refused. Writes need more than read-only access (ADR-0040, ADR-0053).

use std::path::{Component, Path, PathBuf};

use crate::agents::cli::access::Access;

/// Why a file request was refused. The text goes back to the agent as the JSON-RPC error message.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum FsError {
    Outside(PathBuf),
    NotAbsolute(PathBuf),
    ReadOnly,
    Io(String),
}

impl std::fmt::Display for FsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Outside(path) => write!(f, "{} is outside the working directory", path.display()),
            Self::NotAbsolute(path) => write!(f, "{} is not an absolute path", path.display()),
            Self::ReadOnly => f.write_str("this run may not write files"),
            Self::Io(message) => f.write_str(message),
        }
    }
}

/// Resolves `path` against `root`. The file may not exist yet (a write creates it): then its parent
/// must resolve inside `root`, and the file name must be a plain name.
fn resolve(root: &Path, path: &Path) -> Result<PathBuf, FsError> {
    if !path.is_absolute() {
        return Err(FsError::NotAbsolute(path.to_path_buf()));
    }
    let root = root
        .canonicalize()
        .map_err(|error| FsError::Io(format!("working directory unavailable: {error}")))?;
    let resolved = match path.canonicalize() {
        Ok(real) => real,
        Err(_) => {
            let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
                return Err(FsError::Outside(path.to_path_buf()));
            };
            // A dangling symlink would be followed by the write, so it never counts as a new file.
            let dangling = std::fs::symlink_metadata(path).is_ok();
            if dangling || path.components().any(|part| part == Component::ParentDir) {
                return Err(FsError::Outside(path.to_path_buf()));
            }
            let parent = parent
                .canonicalize()
                .map_err(|_| FsError::Outside(path.to_path_buf()))?;
            parent.join(name)
        }
    };
    if resolved.starts_with(&root) {
        Ok(resolved)
    } else {
        Err(FsError::Outside(path.to_path_buf()))
    }
}

/// Reads a text file, optionally from 1-based `line` for `limit` lines.
pub(super) fn read(
    root: &Path,
    path: &Path,
    line: Option<u32>,
    limit: Option<u32>,
) -> Result<String, FsError> {
    let real = resolve(root, path)?;
    let text = std::fs::read_to_string(&real)
        .map_err(|error| FsError::Io(format!("cannot read {}: {error}", path.display())))?;
    if line.is_none() && limit.is_none() {
        return Ok(text);
    }
    let skip = line.map_or(0, |line| line.saturating_sub(1) as usize);
    let take = limit.map_or(usize::MAX, |limit| limit as usize);
    Ok(text
        .split_inclusive('\n')
        .skip(skip)
        .take(take)
        .collect::<String>())
}

/// Writes a text file. Refused unless the run may edit.
pub(super) fn write(
    root: &Path,
    access: Access,
    path: &Path,
    content: &str,
) -> Result<(), FsError> {
    if access == Access::ReadOnly {
        return Err(FsError::ReadOnly);
    }
    let real = resolve(root, path)?;
    std::fs::write(&real, content)
        .map_err(|error| FsError::Io(format!("cannot write {}: {error}", path.display())))
}

#[cfg(test)]
#[path = "fs_tests.rs"]
mod tests;
