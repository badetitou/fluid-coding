use super::*;
use crate::{
    forge::tests::{MockServer, github_input},
    routes::test_support::{app, get_on, write_on},
};
use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn keys(list: &serde_json::Value) -> Vec<String> {
    list.as_array()
        .expect("tasks")
        .iter()
        .map(|task| task["key"].as_str().expect("key").to_string())
        .collect()
}

#[tokio::test]
async fn a_local_task_is_archived_hidden_and_restorable() {
    let app = app();
    let (status, archived) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A12/archive",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(archived["status"], "archived");

    let (_, board) = get_on(&app, "/api/tasks").await;
    assert!(!keys(&board).contains(&"local:12".to_string()));
    let (_, view) = get_on(&app, "/api/tasks?statuses=archived").await;
    assert_eq!(keys(&view), vec!["local:12".to_string()]);

    let (status, restored) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A12/restore",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(restored["status"], "todo");
    let (_, board) = get_on(&app, "/api/tasks").await;
    assert!(keys(&board).contains(&"local:12".to_string()));
}

#[tokio::test]
async fn restore_rejects_tasks_that_are_not_archived() {
    let app = app();
    let (status, _) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A12/restore",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A999/archive",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

fn forge_workspace() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("fluid-archive-{nanos}-{}", std::process::id()));
    fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
    fs::write(
        path.join(".fluid-coding/project.json"),
        json!({
            "version": 1, "id": "archive-one", "name": "Archive one",
            "repos": [{ "key": "app", "path": ".", "remoteUrl": "https://github.com/badetitou/fluid.git" }],
            "settings": { "taskProviders": ["github"] },
        })
        .to_string(),
    )
    .expect("manifest");
    path
}

async fn forge_app(mock: &MockServer, workspace: &Path) -> (Router, AppState) {
    let state = AppState::try_new_in(workspace.to_path_buf()).expect("forge state");
    state
        .forge()
        .fetch(&fluid_core::ForgeRequest::AddAccount(github_input(
            mock,
            "ghp_archive_secret",
        )))
        .await
        .expect("account");
    (crate::app(state.clone()), state)
}

#[tokio::test]
async fn a_forge_task_is_closed_on_the_forge() {
    let mut mock = MockServer::github();
    let workspace = forge_workspace();
    let (app, _) = forge_app(&mock, &workspace).await;
    let (_, created) = write_on(
        &app,
        Method::POST,
        "/api/tasks",
        json!({ "title": "Remote", "source": "github" }),
    )
    .await;
    assert_eq!(created["key"], "github:badetitou/fluid#77");

    let (status, closed) = write_on(
        &app,
        Method::POST,
        "/api/tasks/github%3Abadetitou%2Ffluid%2377/archive",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!(closed["status"], "done");
    let writes = mock.writes();
    assert_eq!(
        writes.last().expect("close").0,
        "/api/v3/repos/badetitou/fluid/issues/77"
    );
    assert_eq!(
        writes.last().expect("close").1,
        json!({ "state": "closed" })
    );
    mock.stop();
    fs::remove_dir_all(workspace).expect("cleanup");
}

#[tokio::test]
async fn a_forge_failure_is_reported_and_the_task_is_left_as_is() {
    let mut mock = MockServer::github();
    let workspace = forge_workspace();
    let (app, state) = forge_app(&mock, &workspace).await;
    // The mock answers 404 for issue 99, like a forge that refuses the write.
    let mut task = Task::local(99, "Remote", "2026-11-26T10:00:00Z");
    task.key = "github:badetitou/fluid#99".into();
    task.source = TaskSource::Github;
    state.workspace().await.tasks.write().await.upsert(task);

    let (status, error) = write_on(
        &app,
        Method::POST,
        "/api/tasks/github%3Abadetitou%2Ffluid%2399/archive",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(
        error["error"]
            .as_str()
            .is_some_and(|m| m.contains("could not close"))
    );
    let workspace_state = state.workspace().await;
    let tasks = workspace_state.tasks.read().await;
    assert_eq!(
        tasks.get("github:badetitou/fluid#99").expect("task").status,
        TaskStatus::Todo
    );
    drop(tasks);
    mock.stop();
    fs::remove_dir_all(workspace).expect("cleanup");
}

#[test]
fn forge_slug_is_read_from_the_task_key() {
    assert_eq!(forge_slug("github:owner/repo#12"), Some("owner/repo"));
    assert_eq!(
        forge_slug("gitlab:group/sub/proj#3"),
        Some("group/sub/proj")
    );
    assert_eq!(forge_slug("local:1"), None);
}

#[test]
fn cleanup_considers_the_branch_only_when_the_setting_is_on() {
    let mut task = Task::local(7, "Fix it", "2026-12-01T00:00:00Z");
    task.branch = Some("7-fix".into());
    assert_eq!(cleanup_branch(false, &task), None, "setting off: untouched");
    assert_eq!(cleanup_branch(true, &task), Some("7-fix".into()));
}

#[test]
fn cleanup_falls_back_to_the_derived_branch_name() {
    let task = Task::local(7, "Fix it", "2026-12-01T00:00:00Z");
    assert_eq!(
        cleanup_branch(true, &task),
        Some(fluid_core::branch_name(&task))
    );
}
