//! Bounded, deterministic source discovery. Every discovered path is checked with the pure path
//! helpers from `fluid-core` before it can become an entity.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use fluid_core::{Project, Repo, validate_relative_path};

use crate::error::IndexError;

pub(crate) const MAX_FILES: usize = 2000;
pub(crate) const MAX_FILE_BYTES: u64 = 512 * 1024;
const SKIP_DIRS: [&str; 5] = ["node_modules", "target", "dist", "build", ".fluid-coding"];
const SOURCE_SUFFIXES: [&str; 9] = [
    ".ts", ".tsx", ".js", ".jsx", ".java", ".rs", ".st", ".tonel", ".py",
];
const PROJECT_MARKERS: [&str; 5] = [
    "package.json",
    "tsconfig.json",
    "pom.xml",
    "go.mod",
    "Cargo.toml",
];

#[derive(Debug, Clone)]
pub(crate) struct SourceFile {
    pub(crate) repo_key: String,
    /// Repo-relative, slash-separated. Git status uses this shape.
    pub(crate) relative_path: String,
    /// `<repoKey>/<relative>`, the path handed to the language providers.
    pub(crate) provider_path: String,
    pub(crate) source: String,
}

#[derive(Debug, Clone)]
struct Candidate {
    repo_key: String,
    relative_path: String,
    absolute_path: PathBuf,
}

/// Collect at most [`MAX_FILES`] UTF-8 source files across all declared repositories.
pub(crate) fn collect(
    project: &Project,
    warnings: &mut Vec<String>,
) -> Result<Vec<SourceFile>, IndexError> {
    let root = Path::new(&project.workspace_root);
    let canonical_root = fs::canonicalize(root).map_err(|source| IndexError::WorkspaceIo {
        path: project.workspace_root.clone(),
        source,
    })?;

    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    let mut candidates = Vec::new();
    for repo in repos {
        let Some(path) = repo.local_path() else {
            warnings.push(format!(
                "repo `{}` has no local path; skipping local scan",
                repo.key
            ));
            continue;
        };
        validate_relative_path(path, true, "repo.path")?;
        let repo_root = root.join(path);
        let metadata = match fs::symlink_metadata(&repo_root) {
            Ok(metadata) => metadata,
            Err(source) => {
                warnings.push(format!(
                    "cannot inspect repo `{}` at `{}`: {source}",
                    repo.key,
                    repo_root.display()
                ));
                continue;
            }
        };
        if metadata.file_type().is_symlink() {
            warnings.push(format!("repo `{}` is a symlink; skipped", repo.key));
            continue;
        }
        let canonical_repo = match fs::canonicalize(&repo_root) {
            Ok(path) => path,
            Err(source) => {
                warnings.push(format!(
                    "cannot resolve repo `{}` at `{}`: {source}",
                    repo.key,
                    repo_root.display()
                ));
                continue;
            }
        };
        if !canonical_repo.starts_with(&canonical_root) {
            warnings.push(format!(
                "repo `{}` resolves outside the workspace root; skipped",
                repo.key
            ));
            continue;
        }
        collect_repo(project, repo, &repo_root, warnings, &mut candidates);
    }

    candidates.sort_by(|left, right| {
        (left.repo_key.as_str(), left.relative_path.as_str())
            .cmp(&(right.repo_key.as_str(), right.relative_path.as_str()))
    });
    let excess = candidates.len().saturating_sub(MAX_FILES);
    if excess > 0 {
        warnings.push(format!(
            "file cap {MAX_FILES} reached; {excess} files skipped"
        ));
        candidates.truncate(MAX_FILES);
    }

    let mut files = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let bytes = match fs::read(&candidate.absolute_path) {
            Ok(bytes) => bytes,
            Err(source) => {
                warnings.push(format!(
                    "cannot read `{}` in repo `{}`: {source}",
                    candidate.relative_path, candidate.repo_key
                ));
                continue;
            }
        };
        match String::from_utf8(bytes) {
            Ok(source) => files.push(SourceFile {
                provider_path: format!("{}/{}", candidate.repo_key, candidate.relative_path),
                repo_key: candidate.repo_key,
                relative_path: candidate.relative_path,
                source,
            }),
            Err(error) => warnings.push(format!(
                "skipped non-UTF-8 file `{}` in repo `{}`: {error}",
                candidate.relative_path, candidate.repo_key
            )),
        }
    }
    Ok(files)
}

fn collect_repo(
    project: &Project,
    repo: &Repo,
    repo_root: &Path,
    warnings: &mut Vec<String>,
    candidates: &mut Vec<Candidate>,
) {
    let mut stack = vec![repo_root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(source) => {
                warnings.push(format!(
                    "cannot read directory `{}` in repo `{}`: {source}",
                    directory.display(),
                    repo.key
                ));
                continue;
            }
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(source) => {
                    warnings.push(format!(
                        "cannot inspect `{}` in repo `{}`: {source}",
                        path.display(),
                        repo.key
                    ));
                    continue;
                }
            };
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if metadata.file_type().is_symlink() {
                warnings.push(format!(
                    "skipped symlink `{}` in repo `{}`",
                    path.display(),
                    repo.key
                ));
                continue;
            }
            if metadata.is_dir() {
                if name.starts_with('.') || SKIP_DIRS.contains(&name.as_ref()) {
                    continue;
                }
                stack.push(path);
                continue;
            }
            if !metadata.is_file() || !is_indexable(&name) {
                continue;
            }
            let Some(relative) = path.strip_prefix(repo_root).ok().and_then(slash_path) else {
                warnings.push(format!(
                    "skipped non-UTF-8 path `{}` in repo `{}`",
                    path.display(),
                    repo.key
                ));
                continue;
            };
            if metadata.len() > MAX_FILE_BYTES {
                warnings.push(format!(
                    "skipped file `{}` in repo `{}`: larger than {} bytes",
                    relative, repo.key, MAX_FILE_BYTES
                ));
                continue;
            }
            if let Err(error) = validate_relative_path(&relative, false, "file.path") {
                warnings.push(format!(
                    "skipped invalid path `{}` in repo `{}`: {error}",
                    relative, repo.key
                ));
                continue;
            }
            match project.scope_path(&repo.key, &relative) {
                Ok(scoped) => candidates.push(Candidate {
                    repo_key: repo.key.clone(),
                    relative_path: relative,
                    absolute_path: scoped.absolute_path,
                }),
                Err(error) => warnings.push(format!(
                    "skipped out-of-scope path `{}` in repo `{}`: {error}",
                    relative, repo.key
                )),
            }
        }
    }
}

fn is_indexable(name: &str) -> bool {
    PROJECT_MARKERS.contains(&name) || SOURCE_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
}

fn slash_path(path: &Path) -> Option<String> {
    let parts = path
        .components()
        .map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_sources_and_manifest_are_indexable() {
        assert!(is_indexable("Cargo.toml"));
        assert!(is_indexable("lib.rs"));
        assert!(is_indexable("src/main.rs"));
        assert!(!is_indexable("notes.txt"));
    }
}
