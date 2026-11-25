//! HTTP surface for optional narrative plugins. Mount with `.nest("/narrative", narrative::api())`
//! so the paths are `GET /api/narrative/plugins` and `POST /api/narrative/{id}`.
//!
//! A narrative response is enrichment only. Facts and checks never depend on it.

use axum::{Json, Router, extract::Path, routing::get, routing::post};
use fluid_core::{NarrativeRequest, NarrativeResponse, PluginManifest};

use crate::{AppState, error::ApiError, llm};

pub(crate) fn api() -> Router<AppState> {
    Router::new()
        .route("/plugins", get(plugins))
        .route("/{id}", post(narrate))
}

pub(crate) async fn plugins() -> Json<Vec<PluginManifest>> {
    Json(llm::registry())
}

pub(crate) async fn narrate(
    Path(id): Path<String>,
    Json(request): Json<NarrativeRequest>,
) -> Result<Json<NarrativeResponse>, ApiError> {
    let plugin =
        llm::build(&id).ok_or_else(|| ApiError::not_found("narrative plugin not found"))?;
    let response = plugin
        .narrate(&request)
        .await
        .map_err(ApiError::bad_request)?;
    Ok(Json(response))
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
            .route("/{id}", post(narrate))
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
    async fn lists_narrative_manifests() {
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
        assert_eq!(ids, ["deterministic", "cli"]);
    }

    #[tokio::test]
    async fn deterministic_plugin_needs_no_llm() {
        let (status, body) = post_json(
            "/deterministic",
            json!({
                "facts": {
                    "files": [{ "path": "a.ts" }],
                    "risk": { "level": "medium" }
                },
                "tone": "concise",
                "maxWords": 40
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(body["text"].as_str().is_some_and(|text| !text.is_empty()));
        assert_eq!(body["deterministic"], true);
    }

    #[tokio::test]
    async fn unknown_plugin_is_not_found() {
        let (status, _) = post_json("/unknown", json!({ "facts": {} })).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
