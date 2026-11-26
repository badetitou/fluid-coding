use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::json;

use crate::{
    AppState,
    routes::test_support::{get, get_on, write_on},
};

const PARKED: &str = "---\nid: 1\ntitle: Record demo videos\nstatus: parked\ncreated: 2026-11-25\nowner: claude\n---\n\n## Context\nBody.\n";

/// A throwaway configured project; never the real repository's `.claude/issues`.
fn project_copy() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let root =
        std::env::temp_dir().join(format!("fluid-task-local-{nanos}-{}", std::process::id()));
    fs::create_dir_all(root.join(".fluid-coding")).expect("config");
    fs::create_dir_all(root.join(".claude/issues")).expect("issues");
    fs::write(
        root.join(".fluid-coding/project.json"),
        r#"{"version":1,"id":"copy","name":"Copy","repos":[{"key":"app","path":"."}]}"#,
    )
    .expect("manifest");
    fs::write(root.join(".claude/issues/1-demo-videos.md"), PARKED).expect("issue");
    root
}

fn app_on(root: &Path) -> Router {
    crate::app(AppState::try_new_in(root.to_path_buf()).expect("state"))
}

#[tokio::test]
async fn creating_a_task_writes_the_file_and_survives_a_restart() {
    let root = project_copy();
    let app = app_on(&root);
    let (status, created) = write_on(
        &app,
        Method::POST,
        "/api/tasks",
        json!({ "title": "Probe persistence", "source": "local" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        created["key"], "local:2",
        "number follows the parked file on disk"
    );
    let file = root.join(".claude/issues/2-probe-persistence.md");
    assert!(
        fs::read_to_string(&file)
            .expect("file")
            .contains("title: Probe persistence")
    );

    let restarted = app_on(&root);
    let (status, tasks) = get_on(&restarted, "/api/tasks").await;
    assert_eq!(status, StatusCode::OK);
    let titles = tasks
        .as_array()
        .expect("tasks")
        .iter()
        .map(|task| task["title"].as_str().unwrap_or_default().to_string())
        .collect::<Vec<_>>();
    assert!(
        titles.contains(&"Probe persistence".to_string()),
        "{titles:?}"
    );
    assert!(
        titles.contains(&"Record demo videos".to_string()),
        "{titles:?}"
    );
    fs::remove_dir_all(root).ok();
}

#[tokio::test]
async fn patching_the_status_rewrites_the_front_matter_and_keeps_extra_keys() {
    let root = project_copy();
    let app = app_on(&root);
    let (status, moved) = write_on(
        &app,
        Method::PATCH,
        "/api/tasks/local%3A1",
        json!({ "status": "in_review" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved["status"], "in_review");
    let text = fs::read_to_string(root.join(".claude/issues/1-demo-videos.md")).expect("file");
    assert!(text.contains("\nstatus: in-review\n"), "{text}");
    assert!(text.contains("owner: claude"), "{text}");
    fs::remove_dir_all(root).ok();
}

#[tokio::test]
async fn an_unknown_status_stays_visible_and_is_reported_as_a_warning() {
    let root = project_copy();
    let app = app_on(&root);
    let (_, tasks) = get_on(&app, "/api/tasks").await;
    assert_eq!(tasks.as_array().expect("tasks").len(), 1);
    assert_eq!(tasks[0]["status"], "todo");
    let (status, warnings) = get_on(&app, "/api/tasks/warnings").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(warnings.as_array().expect("warnings").len(), 1);
    assert_eq!(warnings[0]["path"], ".claude/issues/1-demo-videos.md");
    assert!(
        warnings[0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("parked"))
    );
    fs::remove_dir_all(root).ok();
}

#[tokio::test]
async fn a_failed_write_is_an_error_and_leaves_the_cache_untouched() {
    let root = project_copy();
    let app = app_on(&root);
    fs::remove_dir_all(root.join(".claude/issues")).expect("remove");
    fs::write(root.join(".claude/issues"), "blocker").expect("blocker");
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/tasks",
        json!({ "title": "Cannot land", "source": "local" }),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    let (_, tasks) = get_on(&app, "/api/tasks").await;
    assert_eq!(tasks.as_array().expect("tasks").len(), 1);
    fs::remove_dir_all(root).ok();
}

#[tokio::test]
async fn demo_mode_has_no_warnings() {
    let (status, warnings) = get("/api/tasks/warnings").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(warnings, json!([]));
}
