use std::path::{Path, PathBuf};

use super::{error::ProjectError, model::Repo};

/// A path resolved inside one member repo. Lexical only: no filesystem access, no symlink checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedPath {
    pub repo_key: String,
    pub relative_path: String,
    pub repo_root: PathBuf,
    pub absolute_path: PathBuf,
}

/// Relative paths must be normal segments only. `.` is allowed solely as the repo root itself.
pub fn validate_relative_path(
    value: &str,
    allow_root_dot: bool,
    field: &'static str,
) -> Result<(), ProjectError> {
    let invalid = || ProjectError::InvalidPath {
        field,
        value: value.to_string(),
    };
    if value.is_empty() || value.trim() != value {
        return Err(invalid());
    }
    if value.starts_with('/') || value.contains('\\') {
        return Err(invalid());
    }
    let bytes = value.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(invalid());
    }
    let segments = value.split('/').collect::<Vec<_>>();
    if segments
        .iter()
        .any(|segment| segment.is_empty() || *segment == "..")
    {
        return Err(invalid());
    }
    if segments.contains(&".") && !(allow_root_dot && segments.len() == 1) {
        return Err(invalid());
    }
    Ok(())
}

/// Validate a path that names a file inside a repo (the repo root itself is not a file).
pub fn validate_file_path(value: &str, field: &'static str) -> Result<(), ProjectError> {
    validate_relative_path(value, false, field)
}

/// Resolve `relative_path` against the member repo named by `repo_key`.
///
/// Rejects absolute paths, `..`, backslashes and anything that does not lexically stay inside the
/// member repo. Paths are never resolved against the workspace root alone: a repo boundary is a
/// write boundary.
pub fn scope_path(
    workspace_root: impl AsRef<Path>,
    repos: &[Repo],
    repo_key: &str,
    relative_path: &str,
) -> Result<ScopedPath, ProjectError> {
    let repo = repos
        .iter()
        .find(|repo| repo.key == repo_key)
        .ok_or_else(|| ProjectError::UnknownRepo(repo_key.to_string()))?;
    repo.validate()?;
    validate_file_path(relative_path, "path")?;
    let root = workspace_root.as_ref();
    if root.as_os_str().is_empty() {
        return Err(ProjectError::InvalidPath {
            field: "workspaceRoot",
            value: String::new(),
        });
    }
    let path = repo
        .local_path()
        .ok_or_else(|| ProjectError::MissingRepoPath(repo.key.clone()))?;
    let repo_root = root.join(path);
    let absolute_path = repo_root.join(relative_path);
    if !absolute_path.starts_with(&repo_root) || absolute_path == repo_root {
        return Err(ProjectError::InvalidPath {
            field: "path",
            value: relative_path.to_string(),
        });
    }
    Ok(ScopedPath {
        repo_key: repo.key.clone(),
        relative_path: relative_path.to_string(),
        repo_root,
        absolute_path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::model::{ProjectTrust, Repo};

    fn repos() -> Vec<Repo> {
        vec![
            Repo {
                key: "web".into(),
                path: Some("apps/web".into()),
                remote_url: None,
                default_branch: None,
                languages: Vec::new(),
                trust: None,
                trusted: true,
            },
            Repo {
                key: "root".into(),
                path: Some(".".into()),
                remote_url: None,
                default_branch: None,
                languages: Vec::new(),
                trust: Some(ProjectTrust::Edit),
                trusted: true,
            },
        ]
    }

    #[test]
    fn accepts_normal_paths_in_the_declared_repo() {
        let scoped = scope_path("/work", &repos(), "web", "src/main.ts").expect("scope");
        assert_eq!(
            scoped.absolute_path,
            Path::new("/work/apps/web/src/main.ts")
        );
        let scoped = scope_path("/work", &repos(), "root", "README.md").expect("scope");
        assert_eq!(scoped.absolute_path, Path::new("/work/README.md"));
    }

    #[test]
    fn rejects_traversal_absolute_and_cross_repo_paths() {
        for value in [
            "../core/lib.rs",
            "src/../../outside",
            "/tmp/absolute",
            "C:\\temp",
            "src\\windows",
            "apps//web/file",
            "./file",
            "",
            " ",
        ] {
            assert!(
                scope_path("/work", &repos(), "web", value).is_err(),
                "expected rejection for `{value}`"
            );
        }
        assert!(scope_path("/work", &repos(), "missing", "a.ts").is_err());
    }

    #[test]
    fn a_remote_only_repo_has_no_scoped_local_path() {
        let mut repos = repos();
        repos[0].path = None;
        assert!(matches!(
            scope_path("/work", &repos, "web", "src/main.ts"),
            Err(ProjectError::MissingRepoPath(_))
        ));
    }

    #[test]
    fn repo_paths_allow_only_the_root_dot() {
        assert!(validate_relative_path(".", true, "repo.path").is_ok());
        assert!(validate_relative_path("./apps", true, "repo.path").is_err());
        assert!(validate_relative_path("../apps", true, "repo.path").is_err());
        assert!(validate_relative_path("apps/web", true, "repo.path").is_ok());
    }
}
