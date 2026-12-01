use crate::routes::test_support::{app, get_on, write_on};
use axum::http::{Method, StatusCode};
use serde_json::json;

async fn new_local_task(app: &axum::Router) -> String {
    let (status, task) = write_on(
        app,
        Method::POST,
        "/api/tasks",
        json!({ "title": "Open me" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{task}");
    task["key"].as_str().expect("key").replace(':', "%3A")
}

#[tokio::test]
async fn an_unknown_task_is_not_found() {
    let app = app();
    let (status, _) = get_on(&app, "/api/tasks/local%3A999999/pull-request").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A999999/pull-request",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn without_a_forge_account_the_bar_keeps_the_local_merge() {
    let app = app();
    let key = new_local_task(&app).await;
    let (status, offer) = get_on(&app, &format!("/api/tasks/{key}/pull-request")).await;
    assert_eq!(status, StatusCode::OK, "{offer}");
    assert_eq!(offer, json!({ "provider": null }));
}

#[tokio::test]
async fn only_a_task_in_review_opens_a_pull_request() {
    let app = app();
    let key = new_local_task(&app).await;
    let (status, reason) = write_on(
        &app,
        Method::POST,
        &format!("/api/tasks/{key}/pull-request"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(reason.to_string().contains("in review"), "{reason}");
}
