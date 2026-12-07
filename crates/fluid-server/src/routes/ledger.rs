//! The Finding Ledger API (ADR-0066): `GET` and `PUT /api/review/ledger` for per-rule feedback and the
//! blind-first switch, and `POST /api/review/ledger/view` to apply the ledger (blind first from the
//! review marks, repeat-key dismissal, probation, the per-rule cut) to a `findings` answer. The file is
//! personal and per project (`.fluid-coding/ledger/feedback.json`); times are stamped here, never
//! accepted. The rules are in `fluid_core::ledger`, the file in `fluid_index::ledger`.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};

use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use fluid_core::plugins::result_shapes::PluginFindings;
use fluid_core::{
    LedgerFindings, LedgerOpError, LedgerRequest, LedgerResponse, apply_ledger_ops,
    build_ledger_response, ledger_view,
};
use fluid_index::{LedgerError, LoadedLedger};
use serde_json::json;

use crate::{
    AppState,
    error::ApiError,
    routes::{review::configured_project, review_state::for_analysis},
    time,
};

async fn project_root(state: &AppState) -> Result<PathBuf, ApiError> {
    Ok(PathBuf::from(
        configured_project(state).await?.workspace_root,
    ))
}

/// One lock per ledger file, so two `PUT`s on the same project serialize.
fn lock_for(root: &std::path::Path) -> Arc<tokio::sync::Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>> = OnceLock::new();
    let mut locks = LOCKS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    locks.entry(root.to_path_buf()).or_default().clone()
}

impl From<LedgerError> for ApiError {
    fn from(error: LedgerError) -> Self {
        let unsupported = matches!(error, LedgerError::Unsupported { .. });
        tracing::warn!(%error, "ledger failed");
        if unsupported {
            Self::conflict(error.to_string()).with_code("ledger_unsupported")
        } else {
            Self::internal(error.to_string())
        }
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, LedgerError> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ApiError::internal(format!("ledger task stopped: {error}")))?
        .map_err(ApiError::from)
}

async fn read(root: &std::path::Path) -> Result<LoadedLedger, ApiError> {
    let lock = lock_for(root);
    let _guard = lock.lock().await;
    let root = root.to_path_buf();
    blocking(move || fluid_index::load_ledger(&root, time::now_unix())).await
}

pub(crate) async fn get(State(state): State<AppState>) -> Result<Json<LedgerResponse>, ApiError> {
    let root = project_root(&state).await?;
    let loaded = read(&root).await?;
    Ok(Json(build_ledger_response(
        &loaded.ledger,
        loaded.recovered,
    )))
}

pub(crate) async fn put(
    State(state): State<AppState>,
    Json(request): Json<LedgerRequest>,
) -> Result<Response, ApiError> {
    let root = project_root(&state).await?;
    let lock = lock_for(&root);
    let _guard = lock.lock().await;
    let load_root = root.clone();
    let mut loaded =
        blocking(move || fluid_index::load_ledger(&load_root, time::now_unix())).await?;
    if request
        .if_revision
        .is_some_and(|wanted| wanted != loaded.ledger.revision)
    {
        let payload = json!({
            "error": "the ledger changed since it was read",
            "code": "revision_conflict",
            "state": build_ledger_response(&loaded.ledger, loaded.recovered),
        });
        return Ok((StatusCode::CONFLICT, Json(payload)).into_response());
    }
    apply_ledger_ops(&mut loaded.ledger, &request, &time::now_iso()).map_err(
        |error: LedgerOpError| ApiError::unprocessable(error.to_string()).with_code("invalid_op"),
    )?;
    if !request.ops.is_empty() {
        let saved = loaded.ledger.clone();
        blocking(move || fluid_index::save_ledger(&root, &saved)).await?;
    }
    Ok(Json(build_ledger_response(&loaded.ledger, loaded.recovered)).into_response())
}

/// Blind first reads the review marks of the active review target; without one there are no marks.
pub(crate) async fn view(
    State(state): State<AppState>,
    Json(answer): Json<PluginFindings>,
) -> Result<Json<LedgerFindings>, ApiError> {
    let root = project_root(&state).await?;
    let loaded = read(&root).await?;
    let review = for_analysis(&state).await;
    Ok(Json(ledger_view(&answer, &loaded.ledger, review.as_ref())))
}

#[cfg(test)]
#[path = "ledger_tests.rs"]
mod tests;
