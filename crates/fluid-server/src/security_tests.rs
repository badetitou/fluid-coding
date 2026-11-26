use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
    routing::{get, post},
};
use tower::ServiceExt;

use crate::security::{Denied, Policy, parse_dev_origins, secure};

const P: u16 = 4200;

fn dev() -> Vec<String> {
    vec!["http://127.0.0.1:4100".into(), "bogus".into()]
}

fn router(policy: Policy) -> Router {
    secure(
        Router::new()
            .route("/api/health", get(|| async { "ok" }))
            .route("/api/settings/general", post(|| async { "mutated" }))
            .route("/_telemetry/v1/traces", post(|| async { "traces" })),
        policy,
    )
}

async fn call(
    method: Method,
    uri: &str,
    host: Option<&str>,
    origin: Option<&str>,
) -> axum::response::Response {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(host) = host {
        req = req.header(header::HOST, host);
    }
    if let Some(origin) = origin {
        req = req.header(header::ORIGIN, origin);
    }
    router(Policy::new(P, &dev()))
        .oneshot(req.body(Body::empty()).expect("request"))
        .await
        .expect("response")
}

fn acao(response: &axum::response::Response) -> Option<&str> {
    response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .and_then(|v| v.to_str().ok())
}

#[tokio::test]
async fn foreign_origin_gets_no_cors_headers_on_options_and_get() {
    let preflight = call(
        Method::OPTIONS,
        "/api/settings/general",
        Some("127.0.0.1:4200"),
        Some("https://evil.example"),
    )
    .await;
    assert_eq!(acao(&preflight), None);
    let get = call(
        Method::GET,
        "/api/health",
        Some("127.0.0.1:4200"),
        Some("https://evil.example"),
    )
    .await;
    assert_eq!(acao(&get), None);
}

#[tokio::test]
async fn foreign_host_is_forbidden_including_rebinding() {
    for host in [
        Some("evil.example:4200"),
        Some("evil.example"),
        Some("127.0.0.1:9999"),
        None,
    ] {
        let response = call(Method::GET, "/api/health", host, None).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{host:?}");
    }
}

#[tokio::test]
async fn loopback_origins_and_hosts_are_allowed() {
    for name in ["127.0.0.1", "localhost", "[::1]"] {
        let authority = format!("{name}:{P}");
        let origin = format!("http://{authority}");
        let response = call(Method::GET, "/api/health", Some(&authority), Some(&origin)).await;
        assert_eq!(response.status(), StatusCode::OK, "{name}");
        assert_eq!(acao(&response), Some(origin.as_str()));
    }
}

#[tokio::test]
async fn unsafe_methods_with_foreign_or_null_origin_are_forbidden() {
    for origin in ["https://evil.example", "null"] {
        let response = call(
            Method::POST,
            "/api/settings/general",
            Some("127.0.0.1:4200"),
            Some(origin),
        )
        .await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{origin}");
    }
}

#[tokio::test]
async fn requests_without_origin_pass_including_otlp() {
    let post_otlp = call(
        Method::POST,
        "/_telemetry/v1/traces",
        Some("127.0.0.1:4200"),
        None,
    )
    .await;
    assert_eq!(post_otlp.status(), StatusCode::OK);
    let patch = call(
        Method::POST,
        "/api/settings/general",
        Some("localhost:4200"),
        None,
    )
    .await;
    assert_eq!(patch.status(), StatusCode::OK);
}

#[tokio::test]
async fn dev_origins_are_accepted_as_origin_and_host() {
    let response = call(
        Method::POST,
        "/api/settings/general",
        Some("127.0.0.1:4100"),
        Some("http://127.0.0.1:4100"),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(acao(&response), Some("http://127.0.0.1:4100"));
}

#[test]
fn policy_is_pure_and_case_insensitive() {
    let policy = Policy::new(P, &[]);
    assert_eq!(
        policy.check(&Method::GET, Some("LOCALHOST:4200"), None),
        Ok(())
    );
    assert_eq!(
        policy.check(&Method::GET, Some("localhost:4100"), None),
        Err(Denied::ForeignHost)
    );
    assert_eq!(
        policy.check(&Method::DELETE, Some("localhost:4200"), Some("http://x:1")),
        Err(Denied::ForeignOrigin)
    );
    assert_eq!(
        policy.check(&Method::HEAD, Some("localhost:4200"), Some("http://x:1")),
        Ok(())
    );
}

#[test]
fn dev_origin_parsing_trims_and_drops_empty_entries() {
    assert_eq!(
        parse_dev_origins(" http://a:1 ,, http://b:2,  "),
        vec!["http://a:1".to_string(), "http://b:2".to_string()]
    );
    assert!(parse_dev_origins("").is_empty());
}

#[test]
fn malformed_dev_origins_are_ignored() {
    let bad = [
        "bogus",
        "ftp://a:1",
        "http://[::1]",
        "http://host",
        "http://a:x",
        "http://a:1/p",
        "http://:1",
    ]
    .map(String::from);
    let policy = Policy::new(P, &bad);
    assert_eq!(policy, Policy::new(P, &[]));
}

#[tokio::test]
async fn preflight_from_an_allowed_origin_lists_methods() {
    let response = call(
        Method::OPTIONS,
        "/api/settings/general",
        Some("127.0.0.1:4200"),
        Some("http://127.0.0.1:4200"),
    )
    .await;
    assert_eq!(acao(&response), Some("http://127.0.0.1:4200"));
    let methods = response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_METHODS)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    assert!(
        methods.contains("PATCH") && methods.contains("DELETE"),
        "{methods}"
    );
}

mod wiring {
    use super::*;
    use crate::{AppState, secured_app};
    use serde_json::json;

    #[tokio::test]
    async fn real_router_refuses_foreign_host_and_foreign_origin_patch() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let workspace =
            std::env::temp_dir().join(format!("fluid-sec-{nanos}-{}", std::process::id()));
        let state = AppState::try_new_in(workspace.clone()).expect("state");
        let path = state.inner.settings_path.clone();
        let router = secured_app(state, Policy::new(P, &[]));

        let health = Request::get("/api/health")
            .header(header::HOST, "evil.example:4200")
            .body(Body::empty())
            .expect("request");
        let response = router.clone().oneshot(health).await.expect("response");
        assert_eq!(response.status(), StatusCode::FORBIDDEN);

        let patch = Request::patch("/api/settings/general")
            .header(header::HOST, "127.0.0.1:4200")
            .header(header::ORIGIN, "https://evil.example")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({ "theme": "badetitou-light" }).to_string(),
            ))
            .expect("request");
        let response = router.clone().oneshot(patch).await.expect("response");
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(!path.exists(), "refused PATCH must not write settings");

        let ok = Request::get("/api/health")
            .header(header::HOST, "127.0.0.1:4200")
            .body(Body::empty())
            .expect("request");
        let response = router.oneshot(ok).await.expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let _ = std::fs::remove_dir_all(workspace);
    }
}
