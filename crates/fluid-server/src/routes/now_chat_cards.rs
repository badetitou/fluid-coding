//! Chats sent back to Now: the cards Home shows under the task bar, and the two actions that park a
//! chat there and archive its card. The cards are computed in `fluid-core`; this route only stores flags.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{NowChatCards, now_chat_cards};
use serde_json::{Value, json};

use crate::{AppState, error::ApiError, time::now_iso};

pub(crate) async fn list(State(state): State<AppState>) -> Result<Json<NowChatCards>, ApiError> {
    let sessions = state.inner.chat_sessions.lock().await.sessions()?;
    Ok(Json(now_chat_cards(&sessions)))
}

pub(crate) async fn park(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state
        .inner
        .chat_sessions
        .lock()
        .await
        .park_on_now(&id, &now_iso())?;
    Ok(Json(json!({ "parked": id })))
}

pub(crate) async fn archive(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state
        .inner
        .chat_sessions
        .lock()
        .await
        .archive_now_card(&id)?;
    Ok(Json(json!({ "archived": id })))
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn no_parked_chat_means_no_card() {
        let (status, body) = get("/api/chat/back-to-now").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["cards"], serde_json::json!([]));
    }
}
