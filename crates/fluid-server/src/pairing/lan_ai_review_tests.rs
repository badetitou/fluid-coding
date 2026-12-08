//! The AI review (#319) on the paired-LAN surface: its budget and its run are for this computer only.

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};

use super::{call, paired, project_request};

async fn refused(response: axum::response::Response) -> String {
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let bytes = axum::body::to_bytes(response.into_body(), 10_000)
        .await
        .expect("body");
    String::from_utf8_lossy(&bytes).into_owned()
}

#[tokio::test]
async fn a_paired_device_cannot_set_the_ai_review_budget_however_the_body_is_shaped() {
    let (app, secret) = paired().await;
    let block = r#""aiReview":{"maxFiles":200,"maxDiffBytes":2097152}"#;
    let create = format!(
        r#"{{"id":"x","name":"X","root":"/tmp/x","repos":[{{"key":"a","path":"."}}],"settings":{{{block}}}}}"#
    );
    let bodies = [
        (
            "PATCH",
            "/api/projects/atlas",
            format!(r#"{{"settings":{{{block}}}}}"#),
        ),
        ("POST", "/api/projects", create),
        // A number serde_json::Value cannot hold, in a field the handler ignores: the check is on the
        // typed request, so it cannot depend on a second parse of the body.
        (
            "PATCH",
            "/api/projects/atlas",
            format!(r#"{{"x":1e999,"settings":{{{block}}}}}"#),
        ),
    ];
    for (method, uri, body) in bodies {
        let text = refused(call(&app, project_request(method, uri, &body, &secret)).await).await;
        assert!(text.contains("loopback_only"), "{method} {uri} {body}");
    }
}

#[tokio::test]
async fn other_settings_edits_still_reach_the_handler_and_loopback_can_set_the_budget() {
    let (app, secret) = paired().await;
    let other = r#"{"settings":{"tags":["x"]}}"#;
    let response = call(
        &app,
        project_request("PATCH", "/api/projects/atlas", other, &secret),
    )
    .await;
    assert_eq!(
        response.status(),
        StatusCode::NOT_FOUND,
        "no such project, not 403"
    );
    let loopback = crate::routes::test_support::app();
    let local = Request::patch("/api/projects/atlas")
        .header(header::HOST, "127.0.0.1:4200")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"settings":{"aiReview":{"maxFiles":5}}}"#))
        .expect("request");
    assert_eq!(call(&loopback, local).await.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_paired_device_cannot_start_or_stop_an_ai_review() {
    let (app, secret) = paired().await;
    for path in [
        "/api/analysis/ai-review/findings/run",
        "/api/analysis/ai-review/findings/cancel",
    ] {
        let text = refused(call(&app, project_request("POST", path, "{}", &secret)).await).await;
        assert!(text.contains("loopback_only"), "{path}");
    }
}
