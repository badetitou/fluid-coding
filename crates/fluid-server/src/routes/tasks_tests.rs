use super::*;
use crate::{
    forge::tests::MockServer,
    routes::test_support::{app, get, write_on},
};
use axum::{
    Router,
    http::{Method, StatusCode},
};
use fluid_core::{ForgeAccountInput, ForgeKind, ForgePort};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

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

#[tokio::test]
async fn auto_creation_falls_back_to_the_local_kanban_without_a_forge() {
    let app = app();
    let (status, created) = write_on(
        &app,
        Method::POST,
        "/api/tasks",
        json!({
            "title": "Local fallback", "body": "No forge connected", "source": "auto",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(created["source"], "local");
    assert_eq!(created["key"], "local:14");
    assert_eq!(created["status"], "todo");
}

#[tokio::test]
async fn explicit_forge_creation_reports_a_missing_connection() {
    let app = app();
    let (status, error) = write_on(
        &app,
        Method::POST,
        "/api/tasks",
        json!({
            "title": "Remote issue", "source": "github",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error["error"]
            .as_str()
            .is_some_and(|message| message.contains("not connected"))
    );
}

fn forge_workspace() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("fluid-create-{nanos}-{}", std::process::id()));
    fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
    fs::write(
        path.join(".fluid-coding/project.json"),
        json!({
            "version": 1,
            "id": "forge-one",
            "name": "Forge one",
            "repos": [{
                "key": "app",
                "path": ".",
                "remoteUrl": "https://github.com/badetitou/fluid.git",
            }],
            "settings": { "taskProviders": ["github"] },
        })
        .to_string(),
    )
    .expect("manifest");
    path
}

#[tokio::test]
async fn auto_creation_posts_to_the_connected_forge() {
    let mut mock = MockServer::start(ForgeKind::GitHub);
    let workspace = forge_workspace();
    let state = AppState::try_new_in(workspace.clone()).expect("forge state");
    let token = "ghp_route_secret_1234";
    state
        .forge()
        .fetch(&fluid_core::ForgeRequest::AddAccount(ForgeAccountInput {
            kind: ForgeKind::GitHub,
            label: "Local".into(),
            base_url: Some(format!("{}/api/v3", mock.base_url())),
            username: "alice".into(),
            token: token.into(),
            scopes: vec!["repo".into()],
        }))
        .await
        .expect("account");
    let app: Router = crate::app(state);

    let (status, created) = write_on(
        &app,
        Method::POST,
        "/api/tasks",
        json!({
            "title": "Created from board", "body": "Body from board", "source": "auto",
            "labels": ["agents"],
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(created["source"], "github");
    assert_eq!(created["key"], "github:badetitou/fluid#77");
    assert_eq!(created["status"], "todo");
    assert_eq!(created["labels"], json!(["agents"]));

    let writes = mock.writes();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].0, "/api/v3/repos/badetitou/fluid/issues");
    assert!(
        mock.authorizations()
            .iter()
            .all(|value| value == &format!("Bearer {token}"))
    );
    mock.stop();
    fs::remove_dir_all(workspace).expect("cleanup");
}
