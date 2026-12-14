use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{ChatSession, ChatSessionSummary};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{AppState, error::ApiError};

#[derive(Debug, Deserialize)]
pub(crate) struct RenameRequest {
    title: String,
}

pub(crate) async fn list(
    State(state): State<AppState>,
) -> Result<Json<Vec<ChatSessionSummary>>, ApiError> {
    Ok(Json(state.inner.chat_sessions.lock().await.list()?))
}

pub(crate) async fn get(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<ChatSession>, ApiError> {
    let session = state.inner.chat_sessions.lock().await.get(&id)?;
    Ok(Json(session.with_costs(&state.inner.prices)))
}

pub(crate) async fn rename(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<RenameRequest>,
) -> Result<Json<ChatSession>, ApiError> {
    let session = state
        .inner
        .chat_sessions
        .lock()
        .await
        .rename(&id, &body.title)?;
    Ok(Json(session.with_costs(&state.inner.prices)))
}

pub(crate) async fn delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.inner.chat_sessions.lock().await.delete(&id)?;
    Ok(Json(json!({ "deleted": id })))
}

pub(crate) async fn clear(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let cleared = state.inner.chat_sessions.lock().await.clear()?;
    Ok(Json(json!({ "cleared": cleared })))
}
