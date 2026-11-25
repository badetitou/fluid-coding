use super::*;
use crate::routes::test_support::{app, get, write_on};
use axum::http::StatusCode;

#[tokio::test]
async fn tasks_are_listed_filtered_and_fetched() {
    let (status, tasks) = get("/api/tasks?parent=root").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tasks.as_array().expect("tasks").len(), 3);
    let (status, filtered) = get("/api/tasks?source=github").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(filtered.as_array().expect("tasks").len(), 1);
    let (status, task) = get("/api/tasks/local%3A12").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(task["title"], "Add task tracking to fluid-coding");
}

#[tokio::test]
async fn task_brief_and_markdown_are_generated() {
    let (status, brief) =
        get("/api/tasks/local%3A12/brief?files=AGENTS.md&commands=cargo%20test").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(brief["branch"], "12-add-task-tracking");
    assert_eq!(brief["acceptance"].as_array().expect("acceptance").len(), 3);
    assert_eq!(brief["filesToRead"][0], "AGENTS.md");
    assert_eq!(brief["commands"][0], "cargo test");
    let (status, markdown) = get("/api/tasks/local%3A12/local.md").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        markdown["markdown"]
            .as_str()
            .is_some_and(|text| text.starts_with("---\nid: 12"))
    );
}

#[tokio::test]
async fn creates_and_moves_a_local_task() {
    let app = app();
    let (status, created) = write_on(&app, axum::http::Method::POST, "/api/tasks", json!({
        "title": "Wire tasks into the dock", "body": "## Context\nSmall slice.\n\n## Acceptance criteria\n- [ ] Dock action\n\n## Out of scope\nEdits.",
        "source": "local", "labels": ["agents"],
    })).await;
    assert_eq!(status, StatusCode::OK);
    let key = created["key"].as_str().expect("key");
    assert_eq!(key, "local:14");
    let path = format!("/api/tasks/{}", key.replace(':', "%3A"));
    let (status, moved) = write_on(
        &app,
        axum::http::Method::PATCH,
        &path,
        json!({ "status": "in_review" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved["status"], "in_review");
    let (status, providers) = get("/api/tasks/providers").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(providers.as_array().expect("providers").len(), 3);
}
