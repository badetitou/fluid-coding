//! HTTP surface for connected forges. One tagged endpoint, `POST /api/forge`, mirrors the
//! `ForgeRequest` / `ForgeResponse` wire contract in ADR-0016. Tokens are accepted on add-account
//! only and never appear in a response or an error body.

use axum::{Json, Router, body::Bytes, extract::State, routing::post};
use fluid_core::{ForgeAuthMethod, ForgePort, ForgeRequest, ForgeResponse, PluginError};
use serde_json::Value;

use crate::{
    AppState,
    error::ApiError,
    forge::{UNKNOWN_ACCOUNT, UNKNOWN_REVIEW, ensure_pat},
};

pub(crate) fn api() -> Router<AppState> {
    Router::new()
        .route("/", post(handle))
        .route("/github/device", post(start_github_device))
        .route("/github/device/{id}", post(poll_github_device))
        .route("/gitlab/device", post(start_gitlab_device))
        .route("/gitlab/device/{id}", post(poll_gitlab_device))
}

/// Starts GitHub's device flow: the response carries the code the user types on GitHub.
pub(crate) async fn start_github_device(
    State(state): State<AppState>,
) -> Result<Json<crate::forge::github_device::DeviceStart>, ApiError> {
    let start = state
        .forge()
        .start_github_device()
        .await
        .map_err(to_api_error)?;
    Ok(Json(start))
}

/// Polls the device flow. The token is stored server-side; only the account (no token) is returned.
pub(crate) async fn poll_github_device(
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<crate::forge::github_device::DevicePoll>, ApiError> {
    let poll = state
        .forge()
        .poll_github_device(&id)
        .await
        .map_err(to_api_error)?;
    Ok(Json(poll))
}

pub(crate) async fn start_gitlab_device(
    State(state): State<AppState>,
) -> Result<Json<crate::forge::github_device::DeviceStart>, ApiError> {
    Ok(Json(
        state
            .forge()
            .start_gitlab_device()
            .await
            .map_err(to_api_error)?,
    ))
}

pub(crate) async fn poll_gitlab_device(
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<crate::forge::github_device::DevicePoll>, ApiError> {
    Ok(Json(
        state
            .forge()
            .poll_gitlab_device(&id)
            .await
            .map_err(to_api_error)?,
    ))
}

pub(crate) async fn handle(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<ForgeResponse>, ApiError> {
    let request = parse_request(&body)?;
    let response = state.forge().fetch(&request).await.map_err(to_api_error)?;
    Ok(Json(response))
}

/// Validate untrusted JSON before it reaches the port. `ForgeAccountInput` has no auth-method
/// field, so an explicit `oauth_device` must be caught here rather than silently ignored.
fn parse_request(body: &[u8]) -> Result<ForgeRequest, ApiError> {
    let value: Value =
        serde_json::from_slice(body).map_err(|_| ApiError::bad_request("invalid forge request"))?;
    if let Some(input) = value.get("input") {
        if let Some(method) = input.get("authMethod").and_then(Value::as_str) {
            let method = match method {
                "pat" => ForgeAuthMethod::Pat,
                "oauth_device" => ForgeAuthMethod::OAuthDevice,
                _ => return Err(ApiError::bad_request("unsupported forge auth method")),
            };
            ensure_pat(method).map_err(ApiError::bad_request)?;
        }
    }
    serde_json::from_value(value).map_err(|_| ApiError::bad_request("invalid forge request"))
}

fn to_api_error(error: PluginError) -> ApiError {
    if error.message == UNKNOWN_ACCOUNT || error.message == UNKNOWN_REVIEW {
        ApiError::not_found("forge resource not found")
    } else {
        ApiError::bad_request(error)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    use axum::{
        Router,
        body::{Body, to_bytes},
        http::{Request, StatusCode, header},
    };
    use fluid_core::ForgeKind;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::forge::tests::MockServer;

    fn workspace() -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "fluid-forge-route-{nanos}-{}-{unique}",
            std::process::id()
        ))
    }

    fn app(workspace: &Path) -> Router {
        let state = crate::AppState::try_new_in(workspace.to_path_buf()).expect("route state");
        crate::app(state)
    }

    async fn post(app: &Router, body: Value) -> (StatusCode, String) {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/forge")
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
        (status, String::from_utf8(bytes.to_vec()).expect("utf8"))
    }

    #[tokio::test]
    async fn list_accounts_and_list_reviews_go_through_the_api() {
        let workspace = workspace();
        let mut mock = MockServer::start(ForgeKind::GitLab);
        let app = app(&workspace);
        let token = "glpat-route-secret-1234";

        let (status, body) = post(&app, json!({ "kind": "listAccounts" })).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, r#"{"kind":"accounts","accounts":[]}"#);

        let (status, body) = post(
            &app,
            json!({
                "kind": "addAccount",
                "input": {
                    "kind": "gitlab",
                    "label": "Local GitLab",
                    "baseUrl": format!("{}/api/v4", mock.base_url()),
                    "username": "alice",
                    "token": token,
                    "scopes": ["api"]
                }
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(!body.contains(token));
        let account: Value = serde_json::from_str(&body).expect("account json");
        let account_id = account["account"]["id"].as_str().expect("id").to_string();
        assert_eq!(account["kind"], "account");

        let (status, body) = post(
            &app,
            json!({
                "kind": "listReviews",
                "accountId": account_id,
                "state": "open"
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let reviews: Value = serde_json::from_str(&body).expect("reviews json");
        assert_eq!(reviews["kind"], "reviews");
        let ids: Vec<&str> = reviews["reviews"]
            .as_array()
            .expect("array")
            .iter()
            .map(|review| review["id"].as_str().expect("id"))
            .collect();
        assert!(ids.contains(&"gitlab:group/proj!12"));
        assert!(!body.contains(token));
        assert!(mock.paths().iter().all(|path| !path.contains(token)));

        let (status, body) = post(
            &app,
            json!({
                "kind": "addAccount",
                "input": {
                    "kind": "gitlab",
                    "label": "Local GitLab",
                    "username": "alice",
                    "token": token,
                    "authMethod": "oauth_device"
                }
            }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body.contains("not implemented"));
        assert!(!body.contains(token));

        drop(app);
        mock.stop();
        fs::remove_dir_all(&workspace).expect("cleanup");
    }
}
