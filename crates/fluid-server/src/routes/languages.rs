//! HTTP surface for the built-in static language plugins. Mount with `.nest("/languages", api())`.
//! Live providers (Pharo over PLexus/MCP) use the same core trait and can be added here later.

use axum::{Json, Router, routing::get, routing::post};
use fluid_core::{
    CodeEntity, CodeRelation, LanguagePlugin, LanguageProvider, builtin_language_plugins, classify,
};
use serde::{Deserialize, Serialize};

use crate::{AppState, error::ApiError};

pub(crate) fn api() -> Router<AppState> {
    Router::new()
        .route("/plugins", get(plugins))
        .route("/query", post(query))
}

pub(crate) async fn plugins() -> Json<Vec<LanguageProvider>> {
    Json(
        builtin_language_plugins()
            .iter()
            .map(|plugin| plugin.manifest())
            .collect(),
    )
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LanguageQueryRequest {
    path: String,
    #[serde(default)]
    source: String,
    language: Option<String>,
    #[serde(default = "default_true")]
    symbols: bool,
    #[serde(default = "default_true")]
    relations: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LanguageQueryResponse {
    provider_id: String,
    symbols: Vec<CodeEntity>,
    relations: Vec<CodeRelation>,
}

fn select(path: &str, language: Option<&str>) -> Result<Box<dyn LanguagePlugin>, ApiError> {
    let language = language
        .or_else(|| classify(path))
        .ok_or_else(|| ApiError::bad_request("unknown language; pass `language` explicitly"))?;
    builtin_language_plugins()
        .into_iter()
        .find(|plugin| {
            plugin
                .manifest()
                .languages
                .iter()
                .any(|candidate| candidate == language)
        })
        .ok_or_else(|| ApiError::bad_request(format!("no static provider for `{language}`")))
}

pub(crate) async fn query(
    Json(request): Json<LanguageQueryRequest>,
) -> Result<Json<LanguageQueryResponse>, ApiError> {
    if request.path.trim().is_empty() {
        return Err(ApiError::bad_request("path must not be empty"));
    }
    let plugin = select(&request.path, request.language.as_deref())?;
    let symbols = if request.symbols {
        plugin.symbols(&request.path, &request.source)?
    } else {
        Vec::new()
    };
    let relations = if request.relations {
        plugin.relations(&request.path, &request.source)?
    } else {
        Vec::new()
    };
    Ok(Json(LanguageQueryResponse {
        provider_id: plugin.manifest().id,
        symbols,
        relations,
    }))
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
            .route("/query", post(query))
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
    async fn lists_builtin_provider_manifests() {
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
        let manifests: Vec<LanguageProvider> = serde_json::from_slice(&bytes).expect("json");
        let ids: Vec<&str> = manifests.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "typescript-static",
                "javascript-static",
                "java-static",
                "rust-static",
                "pharo-static"
            ]
        );
    }

    #[tokio::test]
    async fn queries_typescript_by_extension_with_defaults() {
        let (status, body) = post_json(
            "/query",
            json!({
                "path": "src/TagStore.ts",
                "source": "export class TagStore implements Store { get(): void {} }",
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["providerId"], "typescript-static");
        assert!(
            body["symbols"]
                .as_array()
                .is_some_and(|items| !items.is_empty())
        );
    }

    #[tokio::test]
    async fn rejects_unknown_language_and_empty_path() {
        let (status, _) =
            post_json("/query", json!({ "path": "README.md", "source": "text" })).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = post_json(
            "/query",
            json!({ "path": " ", "language": "java", "source": "" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}
