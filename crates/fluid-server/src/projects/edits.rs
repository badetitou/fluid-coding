use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use fluid_core::{
    FilePatch, PatchError, Project, ScopedPath, TrustMode, apply_hunks, scope_path,
    validate_repo_key,
};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::BTreeMap,
    io,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::AppState;

#[derive(Debug)]
pub(crate) enum EditError {
    BadRequest(String),
    NotFound(String),
    Io(String),
}

impl EditError {
    pub(crate) fn bad(error: impl std::fmt::Display) -> Self {
        Self::BadRequest(error.to_string())
    }

    pub(crate) fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    fn io(path: &str, error: io::Error) -> Self {
        Self::Io(format!("I/O error at `{path}`: {error}"))
    }
}

impl From<PatchError> for EditError {
    fn from(error: PatchError) -> Self {
        Self::bad(error)
    }
}

impl IntoResponse for EditError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, message),
            Self::NotFound(message) => (StatusCode::NOT_FOUND, message),
            Self::Io(message) => (StatusCode::INTERNAL_SERVER_ERROR, message),
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

/// Resolve a patch to a member repo of the active project. An omitted `repo` means the active repo.
pub(crate) fn repo_for(project: &Project, file: &FilePatch) -> Result<String, EditError> {
    let key = file.repo_key(&project.active_repo);
    validate_repo_key(key).map_err(EditError::bad)?;
    if project.repo(key).is_none() {
        return Err(EditError::bad(format!("unknown repoKey `{key}`")));
    }
    Ok(key.to_string())
}

/// Directories no edit may write under, in any path segment, case-insensitively: git internals (hooks run as
/// the user), the project's own config and caches (`.fluid-coding/project.json` holds the test command) and
/// the plugin and tool config the server or an agent executes (`.fluid`); `.claude/hooks` and `.claude/commands` are not covered.
const PROTECTED_SEGMENTS: &[&str] = &[".git", ".fluid-coding", ".fluid"];

/// Files that configure something executed (MCP servers, agent hooks), matched on the whole repo-relative
/// path, case-insensitively.
const PROTECTED_FILES: &[&str] = &[
    ".mcp.json",
    ".claude/settings.json",
    ".claude/settings.local.json",
];

/// A deny-list, NOT an exhaustive guarantee: other files can still be made to run code (a package script,
/// a build file, a git config include). Edits are checked by a trust level and a reviewer; this list only
/// closes the places the server itself executes or reads as config.
fn protected(relative: &str) -> bool {
    let parts: Vec<&str> = relative
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    parts.iter().any(|part| {
        PROTECTED_SEGMENTS
            .iter()
            .any(|name| part.eq_ignore_ascii_case(name))
    }) || PROTECTED_FILES
        .iter()
        .any(|file| parts.join("/").eq_ignore_ascii_case(file))
}

/// Refuses a path with a symlink on it: lexically fine (`x/pre-commit`) but `x -> .git/hooks` on disk.
/// Only existing components are looked at; the rest will be created as plain directories.
fn through_symlink(scoped: &ScopedPath) -> Option<String> {
    let mut current = scoped.repo_root.clone();
    for part in std::path::Path::new(&scoped.relative_path).components() {
        current.push(part);
        match std::fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Some(current.display().to_string());
            }
            Ok(_) => {}
            Err(_) => return None,
        }
    }
    None
}

pub(crate) fn scope(
    project: &Project,
    repo_key: &str,
    relative: &str,
) -> Result<ScopedPath, EditError> {
    if protected(relative) {
        return Err(EditError::bad(format!(
            "`{relative}` is protected: edits never touch git internals, `.fluid-coding/`, `.fluid/` or the MCP and agent settings files"
        )));
    }
    let scoped = scope_path(&project.workspace_root, &project.repos, repo_key, relative)
        .map_err(EditError::bad)?;
    if let Some(link) = through_symlink(&scoped) {
        return Err(EditError::bad(format!(
            "`{relative}` goes through the symlink `{link}`; edits never follow links"
        )));
    }
    Ok(scoped)
}

pub(crate) fn read_source(relative: &str, path: &std::path::Path) -> Result<String, EditError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(EditError::io(relative, error)),
    }
}

/// Return the exact prior contents and the intended update. `after` is a full replacement; hunks are
/// applied only when `after` is absent. A missing file is treated as empty so new files can be created.
pub(crate) fn resolve_update(
    relative: &str,
    path: &std::path::Path,
    file: &FilePatch,
) -> Result<(String, String), EditError> {
    if file.after.is_none() && file.hunks.is_empty() {
        return Err(EditError::bad(format!(
            "`{relative}` needs hunks or full `after` content"
        )));
    }
    let source = read_source(relative, path)?;
    let updated = match &file.after {
        Some(after) => after.clone(),
        None => apply_hunks(relative, &source, &file.hunks)?,
    };
    Ok((source, updated))
}

pub(crate) fn write_atomic(
    relative: &str,
    path: &std::path::Path,
    contents: &str,
) -> Result<(), EditError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| EditError::io(relative, error))?;
    }
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let name = format!(
        "{}.fluid-{}-{nonce}.tmp",
        path.file_name()
            .and_then(|part| part.to_str())
            .unwrap_or("file"),
        std::process::id()
    );
    let temporary = path.with_file_name(name);
    std::fs::write(&temporary, contents).map_err(|error| EditError::io(relative, error))?;
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        EditError::io(relative, error)
    })
}

pub(crate) struct Prepared {
    pub(crate) before: BTreeMap<String, String>,
    pub(crate) repos: BTreeMap<String, String>,
    pub(crate) shared_repo: Option<String>,
    pub(crate) updates: Vec<(String, PathBuf, String)>,
}

/// Validate every patch against its declared repo before touching any file.
pub(crate) fn prepare(project: &Project, files: &[FilePatch]) -> Result<Prepared, EditError> {
    if files.is_empty() {
        return Err(EditError::bad("a proposal needs at least one file patch"));
    }
    let mut prepared = Prepared {
        before: BTreeMap::new(),
        repos: BTreeMap::new(),
        shared_repo: None,
        updates: Vec::new(),
    };
    for file in files {
        let key = repo_for(project, file)?;
        let scoped = scope(project, &key, &file.path)?;
        let (source, updated) = resolve_update(&file.path, &scoped.absolute_path, file)?;
        prepared.before.insert(file.path.clone(), source);
        prepared.repos.insert(file.path.clone(), key);
        prepared
            .updates
            .push((file.path.clone(), scoped.absolute_path, updated));
    }
    let first = prepared.repos.values().next().cloned();
    if prepared
        .repos
        .values()
        .all(|key| Some(key) == first.as_ref())
    {
        prepared.shared_repo = first;
        prepared.repos.clear();
    }
    Ok(prepared)
}

pub(crate) async fn active_project(state: &AppState) -> Result<Project, EditError> {
    state
        .inner
        .projects
        .read()
        .await
        .active()
        .ok_or_else(|| EditError::not_found("no active project"))
}

#[derive(Debug, Deserialize)]
pub(crate) struct ApplyRequest {
    trust: Option<String>,
}

pub(crate) fn parse_trust(request: &ApplyRequest) -> Result<TrustMode, EditError> {
    let trust = match request.trust.as_deref() {
        None => TrustMode::default(),
        Some(value) => value
            .parse::<TrustMode>()
            .map_err(|error| EditError::bad(error.to_string()))?,
    };
    match trust {
        TrustMode::Ask | TrustMode::Auto => Ok(trust),
        TrustMode::Task => Err(EditError::bad(
            "trust `task` cannot apply edits; choose `ask` or `auto`",
        )),
    }
}
