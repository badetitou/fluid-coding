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
async fn a_fix_runs_the_agent_on_the_merge_conflict_in_the_task_worktree() {
    let path = start_work_workspace();
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app: Router = crate::app(state.clone());
    let (status, sent) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/fix-conflict",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{sent}");
    assert_eq!(sent["agent"], "opencode");

    let session = settled_session(
        &state,
        sent["conversationId"].as_str().expect("conversation"),
    )
    .await;
    assert_eq!(session.task_key, "local:1");
    assert!(
        session.turns[0]
            .prompt
            .contains("Fix the merge conflict on this task branch")
    );
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn an_unknown_task_is_not_found() {
    let path = start_work_workspace();
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app: Router = crate::app(state.clone());
    let (status, _) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A99/fix-conflict",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    fs::remove_dir_all(path).expect("cleanup");
}
