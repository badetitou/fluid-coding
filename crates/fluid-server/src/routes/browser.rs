//! Agent browser routes (ADR-0051). `open_url` is `POST /api/browser/open`, `read_page_text` is
//! `GET /api/browser/text`; the panel reads `GET /api/browser/page`. Errors keep their typed code.

use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use fluid_core::{BrowserError, BrowserPage};
use serde::Deserialize;
use serde_json::json;

use crate::{AppState, browser};

#[derive(Debug, Deserialize)]
pub(crate) struct OpenRequest {
    url: String,
}

pub(crate) async fn page(State(state): State<AppState>) -> Json<Option<BrowserPage>> {
    Json(state.inner.browser.read().await.clone())
}

pub(crate) async fn open(
    State(state): State<AppState>,
    Json(request): Json<OpenRequest>,
) -> Result<Json<BrowserPage>, BrowserRouteError> {
    browser::open(&state, &request.url)
        .await
        .map(Json)
        .map_err(BrowserRouteError)
}

pub(crate) async fn text(
    State(state): State<AppState>,
) -> Result<Json<BrowserPage>, BrowserRouteError> {
    browser::current(&state)
        .await
        .map(Json)
        .map_err(BrowserRouteError)
}

/// A browser error on the wire: `{ "error": message, "code": code }`.
#[derive(Debug)]
pub(crate) struct BrowserRouteError(BrowserError);

impl IntoResponse for BrowserRouteError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            BrowserError::InvalidUrl(_)
            | BrowserError::UnsupportedScheme(_)
            | BrowserError::BlockedHost(_)
            | BrowserError::UnsupportedContent(_) => StatusCode::UNPROCESSABLE_ENTITY,
            BrowserError::NoPageOpen => StatusCode::CONFLICT,
            BrowserError::LoadFailed(_)
            | BrowserError::Timeout
            | BrowserError::HttpStatus(_)
            | BrowserError::TooLarge
            | BrowserError::RedirectRefused(_) => StatusCode::BAD_GATEWAY,
        };
        let body = json!({ "error": self.0.to_string(), "code": self.0.code() });
        (status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, StatusCode};
    use serde_json::{Value, json};

    use crate::routes::test_support::{app, get, write_on};

    #[tokio::test]
    async fn page_is_null_until_something_is_opened() {
        let (status, body) = get("/api/browser/page").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, Value::Null);
    }

    #[tokio::test]
    async fn reading_text_without_a_page_is_a_typed_conflict() {
        let (status, body) = get("/api/browser/text").await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body["code"], "no_page");
    }

    #[tokio::test]
    async fn blocked_and_invalid_urls_are_refused_without_a_request() {
        let app = app();
        for (url, code) in [
            ("http://127.0.0.1:7878/api/tasks", "blocked_host"),
            ("http://localhost:8080/", "blocked_host"),
            ("file:///etc/hosts", "unsupported_scheme"),
            ("https://user:pw@example.com/", "invalid_url"),
            ("   ", "invalid_url"),
        ] {
            let (status, body) = write_on(
                &app,
                Method::POST,
                "/api/browser/open",
                json!({ "url": url }),
            )
            .await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{url}");
            assert_eq!(body["code"], code, "{url}");
            assert!(body["error"].is_string(), "{url}");
        }
        let (_, page) = get("/api/browser/page").await;
        assert_eq!(page, Value::Null, "a refused open must not change the page");
    }
}
