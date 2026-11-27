use crate::routes::test_support::{app, write_on};
use axum::http::{Method, StatusCode};
use serde_json::json;

async fn new_local_task(app: &axum::Router, title: &str) -> String {
    let (status, task) = write_on(app, Method::POST, "/api/tasks", json!({ "title": title })).await;
    assert_eq!(status, StatusCode::OK, "{task}");
    task["key"].as_str().expect("key").to_string()
}

fn drop_uri(key: &str) -> String {
    format!("/api/tasks/{}/drop", key.replace(':', "%3A"))
}

#[tokio::test]
async fn an_unknown_column_or_task_is_refused() {
    let app = app();
    let key = new_local_task(&app, "Drop target").await;
    let (status, _) = write_on(
        &app,
        Method::POST,
        &drop_uri(&key),
        json!({ "column": "todo" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A999999/drop",
        json!({ "column": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_review_drop_without_a_worktree_is_automatic_and_changes_nothing() {
    let app = app();
    let key = new_local_task(&app, "No worktree yet").await;
    let (status, response) = write_on(
        &app,
        Method::POST,
        &drop_uri(&key),
        json!({ "column": "review" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(response["action"], "none");
    assert_eq!(response["task"]["status"], "todo");
    assert!(response.get("reviewBranch").is_none());
}

#[tokio::test]
async fn a_todo_task_cannot_be_merged_and_an_archived_one_cannot_be_started() {
    let app = app();
    let key = new_local_task(&app, "Not in review").await;
    let (status, reason) = write_on(
        &app,
        Method::POST,
        &drop_uri(&key),
        json!({ "column": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(reason["error"], "Only tasks in review can be merged.");

    let (status, _) = write_on(
        &app,
        Method::POST,
        &format!("/api/tasks/{}/archive", key.replace(':', "%3A")),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, reason) = write_on(
        &app,
        Method::POST,
        &drop_uri(&key),
        json!({ "column": "doing" }),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(reason["error"], "Restore the task before starting it.");
}

#[tokio::test]
async fn starting_by_drop_needs_a_configured_project() {
    let app = app();
    let key = new_local_task(&app, "Start without project").await;
    let (status, _) = write_on(
        &app,
        Method::POST,
        &drop_uri(&key),
        json!({ "column": "doing" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[test]
fn the_drop_request_fixture_parses_as_the_wire_request() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../fixtures/contracts/task-drop.json"
    ))
    .expect("fixture");
    let request: super::DropRequest =
        serde_json::from_value(fixture["request"].clone()).expect("request");
    assert_eq!(request.column, "doing");
    assert_eq!(request.files, vec!["AGENTS.md".to_string()]);
    assert_eq!(request.commands, vec!["cargo test --workspace".to_string()]);
}
