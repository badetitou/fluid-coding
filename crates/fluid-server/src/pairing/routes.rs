//! HTTP surface of pairing. `manage_routes` is mounted on the loopback router only; `lan_routes`
//! (redeem) only on the network router, so a paired phone cannot pair more devices (ADR-0049).

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Deserialize;

use super::{Offer, Status, guard::COOKIE, registry::SESSION_TTL_SECS};
use crate::{AppState, error::ApiError};

pub(crate) fn manage_routes(state: AppState) -> Router {
    Router::new()
        .route("/pair/start", post(start))
        .route("/pair/status", axum::routing::get(status))
        .route("/pair/stop", post(stop))
        .route("/pair/devices/{id}/revoke", post(revoke))
        .with_state(state)
}

pub(crate) fn lan_routes(state: AppState) -> Router {
    Router::new()
        // Unauthenticated and reachable from the whole network: a token is a few dozen bytes.
        .route(
            "/pair/redeem",
            post(redeem).layer(DefaultBodyLimit::max(512)),
        )
        .with_state(state)
}

async fn start(State(state): State<AppState>) -> Result<Json<Offer>, ApiError> {
    state.pairing().start(&state).await.map(Json)
}

async fn status(State(state): State<AppState>) -> Json<Status> {
    Json(state.pairing().status().await)
}

async fn stop(State(state): State<AppState>) -> Json<Status> {
    Json(state.pairing().stop().await)
}

async fn revoke(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Status>, ApiError> {
    state.pairing().revoke(&id).await.map(Json)
}

#[derive(Deserialize)]
struct RedeemRequest {
    token: String,
}

const MAX_LABEL: usize = 60;

async fn redeem(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<RedeemRequest>,
) -> Result<Response, ApiError> {
    let label = device_label(
        headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok()),
    );
    let secret = state.pairing().redeem(&body.token, &label)?;
    let cookie = format!(
        "{COOKIE}={secret}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age={SESSION_TTL_SECS}"
    );
    let value =
        HeaderValue::from_str(&cookie).map_err(|_| ApiError::internal("cookie not valid"))?;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, value)]).into_response())
}

/// A short, display-only label; never trusted for anything else.
pub(crate) fn device_label(user_agent: Option<&str>) -> String {
    let agent = user_agent.unwrap_or("");
    let os = ["iPhone", "iPad", "Android", "Macintosh", "Windows", "Linux"]
        .into_iter()
        .find(|name| agent.contains(name))
        .unwrap_or("Device");
    let browser = ["Firefox", "Edg", "Chrome", "CriOS", "Safari"]
        .into_iter()
        .find(|name| agent.contains(name))
        .map_or("browser", |name| match name {
            "Edg" => "Edge",
            "CriOS" => "Chrome",
            other => other,
        });
    let label = format!("{os} · {browser}");
    label.chars().take(MAX_LABEL).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_short_and_never_echo_the_raw_agent() {
        let safari = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0) AppleWebKit Version/18 Safari/605";
        assert_eq!(device_label(Some(safari)), "iPhone · Safari");
        assert_eq!(
            device_label(Some("<script>alert(1)</script>")),
            "Device · browser"
        );
        assert_eq!(device_label(None), "Device · browser");
    }
}
