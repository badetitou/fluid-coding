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
    // macOS clocks tick in microseconds, so two parallel tests can read the same `nanos`: a counter
    // keeps their directories apart (a shared one made `2-child.md` appear in another test's board).
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "fluid-task-local-{nanos}-{}-{unique}",
        std::process::id()
    ));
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

#[tokio::test]
async fn a_patch_keeps_edits_made_on_disk_since_the_last_load() {
    let root = project_copy();
    let app = app_on(&root);
    let file = root.join(".claude/issues/1-demo-videos.md");
    fs::write(&file, PARKED.replace("Body.", "Body edited by board.py.")).expect("external edit");
    let (status, moved) = write_on(
        &app,
        Method::PATCH,
        "/api/tasks/local%3A1",
        json!({ "status": "in_review" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        moved["body"]
            .as_str()
            .is_some_and(|b| b.contains("edited by board.py"))
    );
    let text = fs::read_to_string(&file).expect("file");
    assert!(text.contains("Body edited by board.py.") && text.contains("status: in-review"));
    fs::remove_dir_all(root).ok();
}

#[tokio::test]
async fn patching_a_task_whose_file_vanished_is_a_404_and_refreshes_the_cache() {
    let root = project_copy();
    let app = app_on(&root);
    fs::remove_file(root.join(".claude/issues/1-demo-videos.md")).expect("remove");
    let (status, _) = write_on(
        &app,
        Method::PATCH,
        "/api/tasks/local%3A1",
        json!({ "status": "done" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, tasks) = get_on(&app, "/api/tasks").await;
    assert_eq!(tasks, json!([]));
    assert_eq!(
        fs::read_dir(root.join(".claude/issues"))
            .expect("dir")
            .count(),
        0
    );
    fs::remove_dir_all(root).ok();
}

#[cfg(unix)]
#[tokio::test]
async fn a_failed_patch_leaves_the_cache_and_the_file_untouched() {
    use std::os::unix::fs::PermissionsExt;
    let root = project_copy();
    let app = app_on(&root);
    let dir = root.join(".claude/issues");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).expect("read-only");
    let (status, _) = write_on(
        &app,
        Method::PATCH,
        "/api/tasks/local%3A1",
        json!({ "status": "done" }),
    )
    .await;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).expect("restore");
    // Running as root would ignore the mode; then the write simply succeeds.
    if status == StatusCode::INTERNAL_SERVER_ERROR {
        let (_, tasks) = get_on(&app, "/api/tasks").await;
        assert_eq!(tasks[0]["status"], "todo");
        let text = fs::read_to_string(dir.join("1-demo-videos.md")).expect("file");
        assert!(text.contains("status: parked"));
        let names = fs::read_dir(&dir).expect("dir").count();
        assert_eq!(names, 1, "no temp file left behind");
    }
    fs::remove_dir_all(root).ok();
}

#[tokio::test]
async fn concurrent_creations_get_distinct_numbers() {
    let root = project_copy();
    let app = app_on(&root);
    let create = |title: &'static str| {
        write_on(
            &app,
            Method::POST,
            "/api/tasks",
            json!({ "title": title, "source": "local" }),
        )
    };
    let ((s1, a), (s2, b), (s3, c)) = tokio::join!(create("One"), create("Two"), create("Three"));
    assert!([s1, s2, s3].iter().all(|s| *s == StatusCode::OK));
    let mut keys = [a, b, c]
        .iter()
        .map(|t| t["key"].as_str().unwrap_or_default().to_string())
        .collect::<Vec<_>>();
    keys.sort();
    assert_eq!(keys, ["local:2", "local:3", "local:4"]);
    assert_eq!(
        fs::read_dir(root.join(".claude/issues"))
            .expect("dir")
            .count(),
        4
    );
    fs::remove_dir_all(root).ok();
}

#[tokio::test]
async fn startup_and_reload_both_link_children() {
    let root = project_copy();
    fs::write(
        root.join(".claude/issues/2-child.md"),
        "---\nid: 2\ntitle: Child\nstatus: todo\nparent: 1\n---\nBody\n",
    )
    .expect("child");
    let app = app_on(&root);
    let (_, parent) = get_on(&app, "/api/tasks/local%3A1").await;
    assert_eq!(parent["children"], json!(["local:2"]));
    let (_, created) = write_on(
        &app,
        Method::POST,
        "/api/tasks",
        json!({ "title": "Another", "source": "local", "parent": "local:1" }),
    )
    .await;
    assert_eq!(created["key"], "local:3");
    let (_, parent) = get_on(&app, "/api/tasks/local%3A1").await;
    assert_eq!(parent["children"], json!(["local:2", "local:3"]));
    fs::remove_dir_all(root).ok();
}

fn forge_issue(number: u64, status: fluid_core::TaskStatus) -> fluid_core::Task {
    let mut task = fluid_core::Task::local(number, "Remote", "2026-11-26T10:00:00Z");
    task.key = format!("github:badetitou/fluid#{number}");
    task.source = fluid_core::TaskSource::Github;
    task.status = status;
    task
}

#[tokio::test]
async fn queuing_an_open_forge_issue_with_no_labels_brief_or_subtasks_is_accepted() {
    let root = project_copy();
    let state = AppState::try_new_in(root.clone()).expect("state");
    let issue = forge_issue(113, fluid_core::TaskStatus::Todo);
    assert!(issue.labels.is_empty() && issue.body.is_empty() && issue.children.is_empty());
    state.workspace().await.tasks.write().await.upsert(issue);
    let app = crate::app(state.clone());
    let (status, body) = write_on(
        &app,
        Method::PATCH,
        "/api/tasks/github%3Abadetitou%2Ffluid%23113",
        json!({ "autowork": true }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["autowork"], json!(true));
    let workspace = state.workspace().await;
    let tasks = workspace.tasks.read().await;
    let stored = tasks.get("github:badetitou/fluid#113").expect("task");
    assert!(stored.autowork);
    assert_eq!(stored.status, fluid_core::TaskStatus::Todo);
    fs::remove_dir_all(root).ok();
}

#[tokio::test]
async fn forge_issues_only_accept_the_autowork_flag_while_open_and_todo() {
    let root = project_copy();
    let state = AppState::try_new_in(root.clone()).expect("state");
    {
        let workspace = state.workspace().await;
        let mut tasks = workspace.tasks.write().await;
        tasks.upsert(forge_issue(113, fluid_core::TaskStatus::Todo));
        tasks.upsert(forge_issue(114, fluid_core::TaskStatus::Done));
    }
    let app = crate::app(state.clone());
    let (status, error) = write_on(
        &app,
        Method::PATCH,
        "/api/tasks/github%3Abadetitou%2Ffluid%23113",
        json!({ "title": "Renamed" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error["error"]
            .as_str()
            .is_some_and(|m| m.contains("read-only"))
    );
    let (status, error) = write_on(
        &app,
        Method::PATCH,
        "/api/tasks/github%3Abadetitou%2Ffluid%23114",
        json!({ "autowork": true }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(error["error"].as_str().is_some_and(|m| m.contains("Todo")));
    let workspace = state.workspace().await;
    let tasks = workspace.tasks.read().await;
    assert!(
        !tasks
            .get("github:badetitou/fluid#113")
            .expect("task")
            .autowork
    );
    assert!(
        !tasks
            .get("github:badetitou/fluid#114")
            .expect("task")
            .autowork
    );
    fs::remove_dir_all(root).ok();
}
