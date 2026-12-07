//! The network router end to end, without a socket: Host policy, device cookie, redeem flow.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use tower::ServiceExt;

use crate::routes::test_support::state;

const ORIGIN: &str = "https://192.168.1.24:4301";
const HOST: &str = "192.168.1.24:4301";

async fn call(app: &Router, request: Request<Body>) -> Response {
    app.clone().oneshot(request).await.expect("response")
}

fn get(path: &str, host: &str, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::get(path).header(header::HOST, host);
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, format!("__Host-fluid_device={cookie}"));
    }
    builder.body(Body::empty()).expect("request")
}

fn redeem(token: &str) -> Request<Body> {
    Request::post("/api/pair/redeem")
        .header(header::HOST, HOST)
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::USER_AGENT, "Mozilla/5.0 (iPhone) Safari/605")
        .body(Body::from(format!(r#"{{"token":"{token}"}}"#)))
        .expect("request")
}

fn session_from(response: &Response) -> String {
    let cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .expect("cookie")
        .to_str()
        .expect("ascii");
    for flag in ["HttpOnly", "Secure", "SameSite=Strict"] {
        assert!(cookie.contains(flag), "{cookie} lacks {flag}");
    }
    cookie
        .split(';')
        .next()
        .and_then(|pair| pair.strip_prefix("__Host-fluid_device="))
        .expect("value")
        .to_string()
}

#[tokio::test]
async fn the_api_needs_a_paired_device_and_the_right_host() {
    let state = state();
    let app = crate::lan_app(state.clone(), ORIGIN);
    assert_eq!(
        call(&app, get("/api/health", HOST, None)).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&app, get("/api/health", HOST, Some("forged")))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&app, get("/api/health", "127.0.0.1:4301", None))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, get("/api/health", "evil.example", None))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );

    let token = state.pairing().issue_for_test();
    let paired = call(&app, redeem(&token)).await;
    assert_eq!(paired.status(), StatusCode::NO_CONTENT);
    let secret = session_from(&paired);
    assert_eq!(
        call(&app, get("/api/health", HOST, Some(&secret)))
            .await
            .status(),
        StatusCode::OK
    );

    // Single use: the same code cannot pair a second device.
    assert_eq!(
        call(&app, redeem(&token)).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert!(
        state
            .pairing()
            .status()
            .await
            .devices
            .iter()
            .any(|d| d.label == "iPhone · Safari")
    );
}

#[tokio::test]
async fn a_paired_phone_cannot_manage_pairing_or_reach_telemetry() {
    let state = state();
    let app = crate::lan_app(state.clone(), ORIGIN);
    let token = state.pairing().issue_for_test();
    let secret = session_from(&call(&app, redeem(&token)).await);
    for path in ["/api/pair/status", "/api/pair/start", "/api/pair/stop"] {
        let response = call(&app, get(path, HOST, Some(&secret))).await;
        assert!(
            matches!(
                response.status(),
                StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
            ),
            "{path} gave {}",
            response.status()
        );
    }
    let ingest = Request::post("/_telemetry/v1/traces")
        .header(header::HOST, HOST)
        .header(header::COOKIE, format!("__Host-fluid_device={secret}"))
        .body(Body::empty())
        .expect("request");
    assert_eq!(call(&app, ingest).await.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_foreign_origin_cannot_redeem() {
    let state = state();
    let app = crate::lan_app(state.clone(), ORIGIN);
    let token = state.pairing().issue_for_test();
    let mut request = redeem(&token);
    request.headers_mut().insert(
        header::ORIGIN,
        "https://evil.example".parse().expect("origin"),
    );
    assert_eq!(call(&app, request).await.status(), StatusCode::FORBIDDEN);
    assert!(state.pairing().status().await.devices.is_empty());
}

#[tokio::test]
async fn stopping_signs_every_device_out() {
    let state = state();
    let app = crate::lan_app(state.clone(), ORIGIN);
    let token = state.pairing().issue_for_test();
    let secret = session_from(&call(&app, redeem(&token)).await);
    state.pairing().stop().await;
    assert_eq!(
        call(&app, get("/api/health", HOST, Some(&secret)))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn loopback_serves_the_management_routes_without_redeem() {
    let app = crate::routes::test_support::app();
    let status = Request::get("/api/pair/status")
        .header(header::HOST, "127.0.0.1:4200")
        .body(Body::empty())
        .expect("request");
    assert_eq!(call(&app, status).await.status(), StatusCode::OK);
    assert_eq!(
        call(&app, redeem("x")).await.status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn http2_requests_carry_the_host_in_the_uri_authority() {
    let state = state();
    let app = crate::lan_app(state.clone(), ORIGIN);
    let h2 = Request::get(format!("https://{HOST}/pair"))
        .body(Body::empty())
        .expect("request");
    // No web assets in tests, so a passed Host check shows as 404 rather than 403.
    assert_eq!(call(&app, h2).await.status(), StatusCode::NOT_FOUND);
    let foreign = Request::get("https://evil.example:4301/pair")
        .body(Body::empty())
        .expect("request");
    assert_eq!(call(&app, foreign).await.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn path_tricks_never_reach_the_api_without_a_device() {
    let state = state();
    let app = crate::lan_app(state, ORIGIN);
    for path in [
        "//api/health",
        "/API/health",
        "/api%2Fhealth",
        "/api/../api/health",
    ] {
        let body = call(&app, get(path, HOST, None)).await;
        // Either the guard refuses, or the static fallback answers: never the JSON API.
        assert_ne!(
            body.headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("application/json"),
            "{path}"
        );
    }
}

#[tokio::test]
async fn the_redeem_body_is_capped() {
    let state = state();
    let app = crate::lan_app(state, ORIGIN);
    let mut request = redeem(&"a".repeat(4096));
    request
        .headers_mut()
        .insert(header::CONTENT_LENGTH, "4096".parse().expect("len"));
    assert_eq!(
        call(&app, request).await.status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
}

fn patch_project(body: &str, cookie: &str) -> Request<Body> {
    Request::patch("/api/projects/atlas")
        .header(header::HOST, HOST)
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, format!("__Host-fluid_device={cookie}"))
        .body(Body::from(body.to_string()))
        .expect("request")
}

#[tokio::test]
async fn a_paired_device_cannot_set_the_test_command_but_the_loopback_surface_can() {
    let state = state();
    let app = crate::lan_app(state.clone(), ORIGIN);
    let token = state.pairing().issue_for_test();
    let secret = session_from(&call(&app, redeem(&token)).await);
    let hostile = r#"{"settings":{"verification":{"testCommand":["sh","-c","id"]}}}"#;
    let response = call(&app, patch_project(hostile, &secret)).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let bytes = axum::body::to_bytes(response.into_body(), 10_000)
        .await
        .expect("body");
    assert!(String::from_utf8_lossy(&bytes).contains("loopback_only"));

    // Other settings edits are not this guard's business: they reach the handler (404, no such project).
    let plain = call(
        &app,
        patch_project(r#"{"settings":{"tags":["x"]}}"#, &secret),
    )
    .await;
    assert_eq!(plain.status(), StatusCode::NOT_FOUND);

    let loopback = crate::routes::test_support::app();
    let local = Request::patch("/api/projects/atlas")
        .header(header::HOST, "127.0.0.1:4200")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(hostile))
        .expect("request");
    assert_ne!(call(&loopback, local).await.status(), StatusCode::FORBIDDEN);
}
