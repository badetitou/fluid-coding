//! What a paired device may not do over the network listener (ADR-0049, ADR-0066 "Finding verification").
//! `settings.verification.testCommand` is a command the server runs as the user, so only a loopback caller
//! (the desktop app, the local web UI) may set it: a request that carries a `verification` block in
//! `settings` to a project route is refused on the LAN surface, whatever the device is paired for.

use axum::{
    Json,
    body::{Body, to_bytes},
    extract::Request,
    http::{Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

/// Largest project body the guard reads; a bigger one is refused rather than passed unchecked.
const MAX_BODY: usize = 256 * 1024;

fn refuse(status: StatusCode, message: &str, code: &str) -> Response {
    (
        status,
        Json(json!({ "error": message, "code": code, "files": [] })),
    )
        .into_response()
}

pub(crate) async fn forbid_verification_edits(request: Request, next: Next) -> Response {
    let writes = !matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    );
    if !writes || !request.uri().path().starts_with("/api/projects") {
        return next.run(request).await;
    }
    let (parts, body) = request.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
        return refuse(
            StatusCode::PAYLOAD_TOO_LARGE,
            "project body too large for the network listener",
            "body_too_large",
        );
    };
    let sets_verification = serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|value| value.get("settings")?.get("verification").cloned())
        .is_some();
    if sets_verification {
        tracing::warn!("a paired device tried to set settings.verification");
        return refuse(
            StatusCode::FORBIDDEN,
            "settings.verification (the test command) can only be edited from this computer",
            "loopback_only",
        );
    }
    next.run(Request::from_parts(parts, Body::from(bytes)))
        .await
}
