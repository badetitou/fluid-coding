//! The chats linked to one task, with the status each has. Read-only: the status is computed from
//! the stored conversations, so the task panel only renders it.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{TaskChats, chats_for_task, estimate_task_cost};

use crate::{AppState, error::ApiError};

pub(crate) async fn task_chats(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<TaskChats>, ApiError> {
    let sessions = state.inner.chat_sessions.lock().await.sessions()?;
    let mut chats = chats_for_task(&sessions, &key);
    chats.cost = estimate_task_cost(&sessions, &key, &state.inner.prices);
    Ok(Json(chats))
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
        assert!(body["cost"].is_null());
    }

    #[tokio::test]
    async fn the_task_response_adds_a_partial_cost_estimate() {
        use crate::routes::test_support::{app_for, get_on, state, workspace};

        let key = format!("local:cost-{}", std::process::id());
        let id = format!("chat-cost-{}", std::process::id());
        let dir = workspace().join(".fluid-coding/sessions");
        std::fs::create_dir_all(&dir).expect("sessions dir");
        let turn = |model: Option<&str>| {
            serde_json::json!({
                "prompt": "p", "agentSession": "s", "messages": ["done"], "patches": [],
                "narrative": null, "createdAt": "2026-12-01T10:00:00Z",
                "model": model,
                "usage": { "input": 1_000_000, "output": 0, "cacheRead": 0 },
                "startedAt": "2026-12-01T10:00:00Z", "endedAt": "2026-12-01T10:01:00Z",
            })
        };
        let chat = serde_json::json!({
            "id": id, "title": "Costed chat", "createdAt": "2026-12-01T10:00:00Z",
            "updatedAt": "2026-12-01T10:01:00Z", "taskKey": key,
            "agent": "fake", "trust": "task",
            "turns": [turn(Some("sonnet")), turn(Some("unknown-model"))],
        });
        std::fs::write(dir.join(format!("{id}.json")), chat.to_string()).expect("session file");
        let app = app_for(&state());
        let uri = format!("/api/tasks/{}%3A{}/chats", "local", &key["local:".len()..]);
        let (status, body) = get_on(&app, &uri).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["chats"][0]["id"], id);
        assert_eq!(body["cost"]["total"]["currency"], "USD");
        assert!((body["cost"]["total"]["amount"].as_f64().unwrap_or(0.0) - 3.0).abs() < 1e-9);
        assert_eq!(body["cost"]["pricedTurns"], 1);
        assert_eq!(body["cost"]["unpricedTurns"], 1);
    }
}
