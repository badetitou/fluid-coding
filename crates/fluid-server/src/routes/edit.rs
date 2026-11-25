use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use fluid_core::{FilePatch, PatchError, PatchProposal, TrustMode, apply_hunks};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io,
    path::{Component, Path as StdPath, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{AppState, time::now_iso};

#[derive(Debug)]
pub(crate) enum EditError {
    BadRequest(String),
    NotFound(String),
    Io(String),
}

impl EditError {
    fn bad(error: impl std::fmt::Display) -> Self {
        Self::BadRequest(error.to_string())
    }

    fn not_found(message: impl Into<String>) -> Self {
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

/// Reject absolute paths and `..` before any filesystem access.
fn resolve_path(workspace: &StdPath, relative: &str) -> Result<PathBuf, EditError> {
    let path = StdPath::new(relative);
    if path.as_os_str().is_empty()
        || path.is_absolute()
        || path.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(EditError::bad(format!(
            "path must be relative and stay inside the workspace: {relative}"
        )));
    }
    Ok(workspace.join(path))
}

fn read_source(relative: &str, path: &StdPath) -> Result<String, EditError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(EditError::io(relative, error)),
    }
}

/// Return the exact prior contents and the intended update. `after` is a full replacement; hunks are
/// applied only when `after` is absent. A missing file is treated as empty so new files can be created.
fn resolve_update(
    relative: &str,
    path: &StdPath,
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

fn write_atomic(relative: &str, path: &StdPath, contents: &str) -> Result<(), EditError> {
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

#[derive(Debug, Deserialize)]
pub(crate) struct ApplyRequest {
    trust: Option<String>,
}

fn parse_trust(request: &ApplyRequest) -> Result<TrustMode, EditError> {
    match request.trust.as_deref().unwrap_or("propose") {
        "edit" => Ok(TrustMode::Edit),
        "auto" => Ok(TrustMode::Auto),
        "propose" => Err(EditError::bad(
            "trust `propose` cannot apply edits; choose `edit` or `auto`",
        )),
        other => Err(EditError::bad(format!(
            "unknown trust `{other}`; expected `edit` or `auto`"
        ))),
    }
}

pub(crate) async fn propose_patch(
    State(state): State<AppState>,
    Json(mut proposal): Json<PatchProposal>,
) -> Result<Json<PatchProposal>, EditError> {
    if proposal.files.is_empty() {
        return Err(EditError::bad("a proposal needs at least one file patch"));
    }
    for file in &proposal.files {
        let path = resolve_path(&state.inner.workspace, &file.path)?;
        resolve_update(&file.path, &path, file)?;
    }
    let mut patches = state.inner.patches.write().await;
    if proposal.id.trim().is_empty() {
        let mut number = patches.len() + 1;
        while patches.contains_key(&format!("edit-{number}")) {
            number += 1;
        }
        proposal.id = format!("edit-{number}");
    }
    if patches.contains_key(&proposal.id) {
        return Err(EditError::bad(format!(
            "proposal `{}` already exists",
            proposal.id
        )));
    }
    patches.insert(proposal.id.clone(), proposal.clone());
    Ok(Json(proposal))
}

pub(crate) async fn list_patches(State(state): State<AppState>) -> Json<Vec<PatchProposal>> {
    let patches = state.inner.patches.read().await;
    Json(patches.values().cloned().collect())
}

pub(crate) async fn get_patch(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<PatchProposal>, EditError> {
    state
        .inner
        .patches
        .read()
        .await
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or_else(|| EditError::not_found("proposal not found"))
}

pub(crate) async fn apply_patch(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ApplyRequest>,
) -> Result<Json<Value>, EditError> {
    parse_trust(&body)?;
    let proposal = state
        .inner
        .patches
        .read()
        .await
        .get(&id)
        .cloned()
        .ok_or_else(|| EditError::not_found("proposal not found"))?;
    let mut before = BTreeMap::new();
    let mut updates = Vec::new();
    for file in &proposal.files {
        let path = resolve_path(&state.inner.workspace, &file.path)?;
        let (source, updated) = resolve_update(&file.path, &path, file)?;
        before.insert(file.path.clone(), source);
        updates.push((file.path.clone(), path, updated));
    }
    let checkpoint =
        state
            .inner
            .checkpoints
            .write()
            .await
            .create(format!("before {id}"), before, &now_iso());
    for (relative, path, contents) in &updates {
        write_atomic(relative, path, contents)?;
    }
    Ok(Json(json!({
        "checkpointId": checkpoint.id,
        "files": proposal.files.iter().map(|file| &file.path).collect::<Vec<_>>(),
    })))
}

pub(crate) async fn list_checkpoints(State(state): State<AppState>) -> Json<Value> {
    let checkpoints = state.inner.checkpoints.read().await;
    Json(json!(
        checkpoints
            .list()
            .map(|checkpoint| json!({
                "id": checkpoint.id,
                "label": checkpoint.label,
                "createdAt": checkpoint.created_at,
                "files": checkpoint.files.keys().collect::<Vec<_>>(),
            }))
            .collect::<Vec<_>>()
    ))
}

pub(crate) async fn restore_checkpoint(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, EditError> {
    let files = state
        .inner
        .checkpoints
        .read()
        .await
        .restore(&id)
        .ok_or_else(|| EditError::not_found("checkpoint not found"))?;
    let mut restored = Vec::new();
    for (relative, contents) in &files {
        let path = resolve_path(&state.inner.workspace, relative)?;
        write_atomic(relative, &path, contents)?;
        restored.push(relative.clone());
    }
    Ok(Json(json!({ "restored": restored })))
}
