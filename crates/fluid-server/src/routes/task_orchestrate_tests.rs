use crate::{
    AppState,
    routes::{
        tasks::tests::{settled_session, start_work_workspace},
        test_support::write_on,
    },
};
use axum::http::{Method, StatusCode};
use serde_json::json;
use std::{fs, path::Path};

fn issue(root: &Path, file: &str, text: &str) {
    fs::write(root.join(".claude/issues").join(file), text).expect("issue");
}

/// Parent 1 (setting `orchestration`) with children 2 and 3, the first child's status as given.
fn chain_workspace(orchestration: &str, first_child: &str) -> std::path::PathBuf {
    let path = start_work_workspace();
    issue(
        &path,
        "1-first.md",
        &format!(
            "---\nid: 1\ntitle: First task\nstatus: todo\norchestration: {orchestration}\n---\n## Context\nParent.\n"
        ),
    );
    for (id, status) in [(2, first_child), (3, "todo")] {
        issue(
            &path,
            &format!("{id}-step.md"),
            &format!(
                "---\nid: {id}\ntitle: Step {id}\nstatus: {status}\nparent: 1\n---\n## Context\nStep.\n"
            ),
        );
    }
    path
}

#[tokio::test]
async fn a_stacked_parent_dropped_on_doing_starts_its_first_child_not_itself() {
    let path = chain_workspace("stacked", "todo");
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, dropped) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/drop",
        json!({ "column": "doing" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{dropped}");
    assert_eq!(dropped["action"], "orchestrate");
    assert_eq!(dropped["orchestration"]["child"], "local:2");
    assert_eq!(dropped["started"]["branch"], "2-step-2");
    assert_eq!(dropped["task"]["status"], "in_progress");
    let session = settled_session(
        &state,
        dropped["started"]["conversationId"].as_str().expect("id"),
    )
    .await;
    assert_eq!(session.task_key, "local:2");

    // The child is now in review, so the next start builds child 3 on child 2's branch.
    let (status, next) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/start", json!({})).await;
    assert_eq!(status, StatusCode::OK, "{next}");
    assert_eq!(next["branch"], "3-step-3");
    let session = settled_session(&state, next["conversationId"].as_str().expect("id")).await;
    assert_eq!(session.task_key, "local:3");
    assert!(session.turns[0].prompt.contains("2-step-2"), "base named");
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn a_parent_with_orchestration_off_starts_itself_as_before() {
    let path = chain_workspace("off", "todo");
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, dropped) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/drop",
        json!({ "column": "doing" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{dropped}");
    assert_eq!(dropped["action"], "start");
    assert_eq!(dropped["started"]["branch"], "1-first-task");
    assert!(dropped.get("orchestration").is_none());
    settled_session(
        &state,
        dropped["started"]["conversationId"].as_str().expect("id"),
    )
    .await;
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn a_busy_chain_starts_nothing_and_says_why() {
    let path = chain_workspace("stacked", "in-progress");
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, refused) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/start", json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .is_some_and(|m| m.contains("already in progress")),
        "{refused}"
    );
    let (status, dropped) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/drop",
        json!({ "column": "doing" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{dropped}");
    assert_eq!(dropped["orchestration"]["idle"], "busy");
    assert!(dropped.get("started").is_none());
    assert!(!path.join(".fluid-coding/worktrees").exists());
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn a_child_after_a_merged_predecessor_starts_on_the_base() {
    let path = chain_workspace("stacked", "done");
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, next) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/start", json!({})).await;
    assert_eq!(status, StatusCode::OK, "{next}");
    assert_eq!(next["branch"], "3-step-3");
    let session = settled_session(&state, next["conversationId"].as_str().expect("id")).await;
    assert_eq!(session.task_key, "local:3");
    assert!(
        !session.turns[0].prompt.contains("Base:"),
        "no stacked base"
    );
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn an_open_predecessor_whose_branch_is_gone_fails_with_the_missing_base() {
    let path = chain_workspace("stacked", "in-review");
    let state = AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state.clone());
    let (status, refused) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/start", json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    assert!(refused.to_string().contains("2-step-2"), "{refused}");
    assert!(refused.to_string().contains("does not exist"), "{refused}");
    fs::remove_dir_all(path).expect("cleanup");
}
