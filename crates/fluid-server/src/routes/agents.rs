//! HTTP surface for agent plugins. Mount with `.nest("/agents", agents::api(state))` so the
//! advertised paths are `GET /api/agents/plugins` and `POST /api/agents/{id}/run`.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
    routing::post,
};
use fluid_core::{AgentRequest, AgentResponse, PluginManifest};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{AppState, agents, error::ApiError};

pub(crate) fn api() -> Router<AppState> {
    Router::new()
        .route("/plugins", get(plugins))
        .route("/{id}/run", post(run))
}

pub(crate) async fn plugins() -> Json<Vec<PluginManifest>> {
    Json(agents::registry())
}

pub(crate) async fn run(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<AgentRequest>,
) -> Result<Json<AgentResponse>, ApiError> {
    if request.task_key.trim().is_empty() {
        return Err(ApiError::bad_request("taskKey must not be empty"));
    }
    let cwd = {
        let projects = state.inner.projects.read().await;
        projects
            .active()
            .map(|project| PathBuf::from(project.workspace_root))
    };
    let agent = agents::build(&id, &state.inner.settings_path, cwd)
        .ok_or_else(|| ApiError::not_found("agent plugin not found"))?;
    let response = agent.run(&request).await.map_err(ApiError::bad_request)?;
    let session = fluid_core::session_from_run(&id, &request.prompt, &response);
    let conversation_id = request
        .conversation_id
        .clone()
        .unwrap_or_else(new_conversation_id);
    state.inner.chat_sessions.lock().await.record(
        &conversation_id,
        &response.agent,
        &request,
        &response,
        &crate::time::now_iso(),
    )?;
    state.inner.sessions.write().await.push(session);
    Ok(Json(response))
}

fn new_conversation_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("chat-{nanos:x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode, header};
    use serde_json::{Value, json};
    use tower::ServiceExt;

    fn local_api() -> Router {
        Router::new()
            .route("/plugins", get(plugins))
            .route("/{id}/run", post(run))
            .with_state(crate::routes::test_support::state())
    }

    async fn post_json(uri: &str, body: Value) -> (StatusCode, Value) {
        let response = local_api()
            .oneshot(
                Request::post(uri)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body.to_string()))
                    .expect("request"),
            )
            .await
            .expect("response");
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("body");
        (status, serde_json::from_slice(&bytes).expect("json"))
    }

    #[tokio::test]
    async fn lists_plugin_manifests() {
        let response = local_api()
            .oneshot(
                Request::get("/plugins")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("body");
        let plugins: Vec<Value> = serde_json::from_slice(&bytes).expect("json");
        let ids: Vec<&str> = plugins
            .iter()
            .filter_map(|plugin| plugin["id"].as_str())
            .collect();
        assert_eq!(ids, ["fluid", "fake", "opencode", "claude-code"]);
    }

    #[tokio::test]
    async fn runs_the_fake_agent_and_returns_a_patch_proposal() {
        let (status, body) = post_json(
            "/fake/run",
            json!({ "taskKey": "local:12", "prompt": "fix the parser", "trust": "propose" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["agent"], "fake");
        assert_eq!(body["patches"].as_array().expect("patches").len(), 1);
    }

    #[tokio::test]
    async fn fluid_agent_asks_for_a_provider_when_general_settings_have_none() {
        let (status, body) = post_json(
            "/fluid/run",
            json!({ "taskKey": "local:12", "prompt": "fix the parser" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let message = body["error"].as_str().expect("error message");
        assert!(message.contains("Settings"), "{message}");
    }

    #[tokio::test]
    async fn unknown_plugin_is_not_found_and_blank_task_key_is_rejected() {
        let (status, _) = post_json(
            "/does-not-exist/run",
            json!({ "taskKey": "local:12", "prompt": "go" }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let (status, body) =
            post_json("/fake/run", json!({ "taskKey": " ", "prompt": "go" })).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().is_some());
    }
}
