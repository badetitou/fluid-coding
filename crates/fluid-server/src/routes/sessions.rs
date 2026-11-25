//! Agent sessions recorded from runs on this server.

use axum::{Json, extract::State};
use fluid_core::AgentSession;

use crate::AppState;

pub(crate) async fn list(State(state): State<AppState>) -> Json<Vec<AgentSession>> {
    Json(state.inner.sessions.read().await.clone())
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn starts_with_no_recorded_sessions() {
        let (status, body) = get("/api/sessions").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, serde_json::json!([]));
    }
}
