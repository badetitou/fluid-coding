//! The board's pull-request route opens a stacked child's request into its predecessor's branch while
//! that request is open, and into the default base otherwise (ADR-0083 decision 6, #372).

use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::{Value, json};

use super::forge_plugin_task_tests::{Fake, app_with};
use super::test_support::write_on;

async fn create(app: &Router, title: &str, parent: Option<&str>) -> String {
    let (status, task) = write_on(
        app,
        Method::POST,
        "/api/tasks",
        json!({ "title": title, "source": "local", "parent": parent }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{task}");
    task["key"].as_str().expect("key").to_string()
}

async fn patch(app: &Router, key: &str, body: Value) {
    let path = format!("/api/tasks/{}", key.replace(':', "%3A"));
    let (status, task) = write_on(app, Method::PATCH, &path, body).await;
    assert_eq!(status, StatusCode::OK, "{task}");
}

async fn open(app: &Router, key: &str) {
    let path = format!("/api/tasks/{}/pull-request", key.replace(':', "%3A"));
    let (status, body) = write_on(app, Method::POST, &path, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// A stacked parent with two children (the first one in review on `first`), the second on `work`.
async fn chain(app: &Router, orchestration: &str, first: Value) -> (String, String) {
    let parent = create(app, "Parent", None).await;
    patch(app, &parent, json!({ "orchestration": orchestration })).await;
    let one = create(app, "Step one", Some(&parent)).await;
    let two = create(app, "Step two", Some(&parent)).await;
    patch(app, &one, first).await;
    patch(
        app,
        &two,
        json!({ "status": "in_review", "branch": "work" }),
    )
    .await;
    (one, two)
}

#[tokio::test]
async fn a_stacked_child_opens_its_request_into_the_open_predecessor_branch() {
    let fake = Fake::new();
    let (app, _) = app_with(fake.clone(), "work").await;
    let (_, two) = chain(
        &app,
        "stacked",
        json!({ "status": "in_review", "branch": "step-one" }),
    )
    .await;
    open(&app, &two).await;
    assert!(
        fake.calls()
            .contains(&"create_review badetitou/fluid work -> step-one".to_string())
    );
}

#[tokio::test]
async fn a_stacked_child_after_a_merge_opens_into_the_default_base() {
    let fake = Fake::new();
    let (app, _) = app_with(fake.clone(), "work").await;
    let (_, two) = chain(
        &app,
        "stacked",
        json!({ "status": "done", "branch": "step-one" }),
    )
    .await;
    open(&app, &two).await;
    assert!(
        fake.calls()
            .contains(&"create_review badetitou/fluid work -> main".to_string())
    );
}

#[tokio::test]
async fn a_plain_task_and_an_unstacked_parent_keep_the_default_base() {
    let fake = Fake::new();
    let (app, _) = app_with(fake.clone(), "work").await;
    let (_, two) = chain(
        &app,
        "off",
        json!({ "status": "in_review", "branch": "step-one" }),
    )
    .await;
    open(&app, &two).await;
    let plain = create(&app, "Plain", None).await;
    patch(
        &app,
        &plain,
        json!({ "status": "in_review", "branch": "work" }),
    )
    .await;
    open(&app, &plain).await;
    let created: Vec<_> = fake
        .calls()
        .into_iter()
        .filter(|c| c.starts_with("create_review"))
        .collect();
    assert_eq!(
        created,
        vec!["create_review badetitou/fluid work -> main"; 2]
    );
}
