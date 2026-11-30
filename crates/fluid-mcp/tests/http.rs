mod common;

use common::{dead_url, spawn_mock};
use fluid_mcp::{BridgeConfig, DelegateClient};

fn client(server: &str) -> DelegateClient {
    let config = BridgeConfig::parse(
        ["--server", server, "--run", "run-1"],
        Some("tok-123".into()),
    )
    .expect("config");
    DelegateClient::new(&config).expect("client")
}

#[tokio::test]
async fn answer_is_returned_and_request_is_well_formed() {
    let mock = spawn_mock(200, r#"{"answer":"done"}"#).await;
    let answer = client(&mock.url).delegate("reviewer", "check it").await;
    assert_eq!(answer.as_deref(), Ok("done"));

    let seen = mock.seen.lock().expect("lock");
    let req = seen.first().expect("one request");
    assert_eq!(req.request_line, "POST /api/runs/run-1/delegate HTTP/1.1");
    assert_eq!(req.header("authorization"), Some("Bearer tok-123"));
    assert!(req.header("origin").is_none(), "no Origin header");
    let body: serde_json::Value = serde_json::from_str(&req.body).expect("json body");
    assert_eq!(
        body,
        serde_json::json!({"member": "reviewer", "task": "check it"})
    );
}

#[tokio::test]
async fn typed_error_keeps_code_and_message() {
    let mock = spawn_mock(
        404,
        r#"{"error":{"code":"unknown_member","message":"no member `x`"}}"#,
    )
    .await;
    let failure = client(&mock.url)
        .delegate("x", "t")
        .await
        .expect_err("error");
    assert_eq!(failure.code, "unknown_member");
    assert_eq!(failure.message, "no member `x`");
}

#[tokio::test]
async fn untyped_error_falls_back_to_the_status() {
    let mock = spawn_mock(502, "bad gateway").await;
    let failure = client(&mock.url)
        .delegate("x", "t")
        .await
        .expect_err("error");
    assert_eq!(failure.code, "http_502");
    assert_eq!(failure.message, "bad gateway");
}

#[tokio::test]
async fn malformed_success_body_is_a_bad_response() {
    let mock = spawn_mock(200, "nope").await;
    let failure = client(&mock.url)
        .delegate("x", "t")
        .await
        .expect_err("error");
    assert_eq!(failure.code, "bad_response");
}

#[tokio::test]
async fn connection_refused_says_fluid_is_not_running() {
    let failure = client(&dead_url().await)
        .delegate("x", "t")
        .await
        .expect_err("error");
    assert_eq!(failure.code, "not_running");
    assert_eq!(failure.message, "fluid-coding is not running");
}
