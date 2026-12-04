use super::*;
use crate::routes::{
    tasks::tests::{settled_session, start_work_workspace},
    test_support::write_on,
};
use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::json;
use std::fs;

#[tokio::test]
async fn a_comment_is_refused_unless_the_task_is_in_review() {
    let path = start_work_workspace();
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app: Router = crate::app(state.clone());
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/comment",
        json!({ "comment": "Please rename it." }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|message| message.contains("in review"))
    );
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn a_blank_comment_is_rejected_and_an_unknown_task_is_not_found() {
    let path = start_work_workspace();
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app: Router = crate::app(state.clone());
    let (status, _) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/comment",
        json!({ "comment": "   " }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A99/comment",
        json!({ "comment": "hello" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn a_comment_reruns_the_agent_in_the_same_worktree_and_returns_to_review() {
    let path = start_work_workspace();
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app: Router = crate::app(state.clone());
    let (status, started) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/start", json!({})).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    settled_session(
        &state,
        started["conversationId"].as_str().expect("conversation"),
    )
    .await;

    let (status, sent) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/comment",
        json!({ "comment": "  Also rename the helper.  " }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{sent}");
    assert_eq!(sent["branch"], "1-first-task");
    assert_eq!(sent["agent"], "opencode");
    assert_eq!(sent["reused"], true);
    assert_eq!(sent["worktree"], started["worktree"]);

    let session = settled_session(
        &state,
        sent["conversationId"].as_str().expect("conversation"),
    )
    .await;
    assert_eq!(session.task_key, "local:1");
    assert!(
        session.turns[0]
            .prompt
            .contains("Review comment from the user")
    );
    assert!(session.turns[0].prompt.contains("Also rename the helper."));

    // The settled run moved the task back to review, so the comment loop can repeat.
    let workspace = state.workspace().await;
    assert_eq!(
        workspace
            .tasks
            .read()
            .await
            .get("local:1")
            .expect("task")
            .status,
        TaskStatus::InReview
    );
    fs::remove_dir_all(path).expect("cleanup");
}
