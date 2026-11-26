//! Agent sessions recorded from runs on this server. They live in memory only.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::AgentSession;
use serde_json::{Value, json};

use crate::{AppState, error::ApiError};

pub(crate) async fn list(State(state): State<AppState>) -> Json<Vec<AgentSession>> {
    Json(state.inner.sessions.read().await.clone())
}

/// Forgets every recorded run in one request. Answers how many were forgotten.
pub(crate) async fn clear(State(state): State<AppState>) -> Json<Value> {
    let mut sessions = state.inner.sessions.write().await;
    let cleared = sessions.len();
    sessions.clear();
    Json(json!({ "cleared": cleared }))
}

/// Forgets one recorded run. The chat conversation it came from is kept.
pub(crate) async fn delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let mut sessions = state.inner.sessions.write().await;
    let before = sessions.len();
    sessions.retain(|session| session.id != id);
    if sessions.len() == before {
        return Err(ApiError::not_found(format!("agent session {id} not found")));
    }
    Ok(Json(json!({ "deleted": id })))
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, StatusCode};
    use fluid_core::{AgentSession, SessionStatus};
    use serde_json::{Value, json};

    use crate::routes::test_support::{get, state, write_on};

    fn session(id: &str) -> AgentSession {
        AgentSession {
            id: id.to_string(),
            provider: "fake".to_string(),
            model: None,
            title: format!("run {id}"),
            status: SessionStatus::Idle,
            files: 0,
            additions: None,
            deletions: None,
            note: String::new(),
        }
    }

    #[tokio::test]
    async fn starts_with_no_recorded_sessions() {
        let (status, body) = get("/api/sessions").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!([]));
    }

    #[tokio::test]
    async fn deletes_one_recorded_session_and_keeps_the_others() {
        let state = state();
        state
            .inner
            .sessions
            .write()
            .await
            .extend([session("agent-1"), session("agent-2")]);
        let app = crate::app(state.clone());

        let (status, body) =
            write_on(&app, Method::DELETE, "/api/sessions/agent-1", Value::Null).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "deleted": "agent-1" }));
        let remaining: Vec<String> = state
            .inner
            .sessions
            .read()
            .await
            .iter()
            .map(|session| session.id.clone())
            .collect();
        assert_eq!(remaining, vec!["agent-2".to_string()]);
    }

    #[tokio::test]
    async fn clears_every_recorded_session_at_once() {
        let state = state();
        state
            .inner
            .sessions
            .write()
            .await
            .extend([session("agent-1"), session("agent-2")]);
        let app = crate::app(state.clone());

        let (status, body) = write_on(&app, Method::DELETE, "/api/sessions", Value::Null).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "cleared": 2 }));
        assert!(state.inner.sessions.read().await.is_empty());
    }

    #[tokio::test]
    async fn deleting_an_unknown_session_is_not_found() {
        let app = crate::app(state());
        let (status, _) = write_on(&app, Method::DELETE, "/api/sessions/nope", Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
