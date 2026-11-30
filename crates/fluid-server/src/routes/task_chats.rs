//! The chats linked to one task, with the status each has. Read-only: the status is computed from
//! the stored conversations, so the task panel only renders it.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{TaskChats, chats_for_task};

use crate::{AppState, error::ApiError};

pub(crate) async fn task_chats(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<TaskChats>, ApiError> {
    let sessions = state.inner.chat_sessions.lock().await.sessions()?;
    Ok(Json(chats_for_task(&sessions, &key)))
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn a_task_without_chat_lists_none() {
        let (status, body) = get("/api/tasks/local%3Ano-chat-ever/chats").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["chats"], serde_json::json!([]));
    }
}
