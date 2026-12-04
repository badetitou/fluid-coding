use super::*;
use crate::{
    forge::tests::{MockServer, github_input},
    routes::test_support::{app, get, write_on},
};
use axum::{
    Router,
    http::{Method, StatusCode},
};
use std::{
    fs,
    path::PathBuf,
    process::Command,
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
async fn the_task_responses_carry_the_derived_nesting() {
    let (_, parent) = get("/api/tasks/local%3A12").await;
    assert_eq!(parent["childCounts"]["total"], 1);
    assert_eq!(parent["childCounts"]["done"], 0);
    assert_eq!(parent["childItems"][0]["key"], "local:13");
    let (_, list) = get("/api/tasks").await;
    let child = list
        .as_array()
        .and_then(|tasks| tasks.iter().find(|task| task["key"] == "local:13"))
        .expect("child");
    assert_eq!(child["parentTitle"], "Add task tracking to fluid-coding");
    assert_eq!(child["parentStatus"], "in_progress");
    assert!(child.get("childCounts").is_none());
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

pub(crate) fn start_work_workspace() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    // Tests run in parallel and the clock can tie, so a counter keeps each workspace unique.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "fluid-start-{nanos}-{}-{unique}",
        std::process::id()
    ));
    fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
    fs::create_dir_all(path.join(".claude/issues")).expect("issues");
    fs::write(
        path.join(".fluid-coding/project.json"),
        json!({
            "version": 1,
            "id": "start-one",
            "name": "Start one",
            "repos": [{ "key": "app", "path": "." }],
        })
        .to_string(),
    )
    .expect("manifest");
    fs::write(
        path.join(".claude/issues/1-first.md"),
        "---\nid: 1\ntitle: First task\nstatus: todo\n---\n## Context\nNeed work.\n\n## Acceptance criteria\n- [ ] Works.\n",
    )
    .expect("issue");
    fs::write(path.join("a.txt"), "one\n").expect("source");
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(args)
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "a.txt"]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.com",
        "commit",
        "-q",
        "-m",
        "init",
    ]);
    fs::write(path.join("a.txt"), "dirty\n").expect("dirty source");
    let mut commands = std::collections::BTreeMap::new();
    commands.insert(
        "opencode".into(),
        crate::agents::scripted_agent_command("full"),
    );
    let settings = crate::settings::GeneralSettings {
        default_agent: Some("opencode".into()),
        commands,
        ..Default::default()
    };
    crate::settings::write(
        &crate::settings::settings_path_in(&path.join(".fluid-home")),
        &settings,
    )
    .expect("settings");
    path
}

#[tokio::test]
async fn starting_work_runs_the_agent_in_a_worktree_and_records_the_session() {
    let path = start_work_workspace();
    let state = AppState::try_new_in(path.clone()).expect("start state");
    let app: Router = crate::app(state.clone());
    let (status, started) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/start?files=AGENTS.md&commands=cargo%20test&rules=one%20issue%20one%20branch",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(started["branch"], "1-first-task");
    assert_eq!(started["agent"], "opencode");
    let worktree = PathBuf::from(started["worktree"].as_str().expect("worktree"));
    assert!(worktree.join("a.txt").exists());
    assert_eq!(
        fs::read_to_string(path.join("a.txt")).expect("main"),
        "dirty\n"
    );
    let conversation = started["conversationId"].as_str().expect("conversation");
    let session = settled_session(&state, conversation).await;
    assert_eq!(session.task_key, "local:1");
    assert_eq!(session.agent, "opencode");
    assert_eq!(session.turns.len(), 1);
    assert!(
        session.turns[0]
            .prompt
            .contains("Implement task local:1 — First task")
    );
    // The run settled with an answer, so the task waits for review instead of staying in progress.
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
    let issue = fs::read_to_string(path.join(".claude/issues/1-first.md")).expect("issue file");
    assert!(issue.contains("status: in-review") && issue.contains("branch: 1-first-task"));
    fs::remove_dir_all(path).expect("cleanup");
}

/// Waits until the background run is over. Its pending turn settles first, but the run is not done
/// then: it still moves the task to review and writes the task file. Returning at the settled turn
/// let a test remove its workspace under that write ("Directory not empty"), so a run in a local
/// task's worktree is over only once the task has left `in_progress`.
pub(crate) async fn settled_session(
    state: &AppState,
    conversation: &str,
) -> fluid_core::ChatSession {
    for _ in 0..400 {
        let session = state
            .inner
            .chat_sessions
            .lock()
            .await
            .get(conversation)
            .expect("session");
        let moved_on = {
            let workspace = state.workspace().await;
            let tasks = workspace.tasks.read().await;
            tasks.get(&session.task_key).is_none_or(|task| {
                task.source != fluid_core::TaskSource::Local
                    || task.status != TaskStatus::InProgress
            })
        };
        if moved_on && session.turns.iter().all(|turn| !turn.pending) {
            return session;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("the background run never settled");
}

fn forge_workspace(settings: Value) -> PathBuf {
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
            "settings": settings,
        })
        .to_string(),
    )
    .expect("manifest");
    path
}

#[tokio::test]
async fn auto_creation_posts_to_the_connected_forge() {
    assert_auto_creation_posts_to_github(json!({ "taskProviders": ["github"] })).await;
}

#[tokio::test]
async fn auto_creation_defaults_to_the_origin_forge_when_no_provider_is_listed() {
    assert_auto_creation_posts_to_github(json!({})).await;
}

async fn assert_auto_creation_posts_to_github(settings: Value) {
    let mut mock = MockServer::github();
    let workspace = forge_workspace(settings);
    let state = AppState::try_new_in(workspace.clone()).expect("forge state");
    let token = "ghp_route_secret_1234";
    state
        .forge()
        .fetch(&fluid_core::ForgeRequest::AddAccount(github_input(
            &mock, token,
        )))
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
