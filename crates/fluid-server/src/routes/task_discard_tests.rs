use crate::routes::test_support::{get_on, write_on};
use axum::http::{Method, StatusCode};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const IN_REVIEW: &str = "---\nid: 1\ntitle: First task\nstatus: in_review\ncreated: 2026-11-25\nowner: claude\nbranch: 1-first-task\n---\n\n## Context\nBody.\n";

fn git(path: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?} failed");
}

/// A configured repo on `main` with an in-review local task whose branch has one commit.
fn repo_with_task() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("fluid-discard-{nanos}-{}", std::process::id()));
    fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
    fs::create_dir_all(path.join(".claude/issues")).expect("issues");
    fs::write(
        path.join(".fluid-coding/project.json"),
        json!({ "version": 1, "id": "discard-one", "name": "Discard", "repos": [{ "key": "app", "path": "." }] })
            .to_string(),
    )
    .expect("manifest");
    fs::write(path.join(".claude/issues/1-first-task.md"), IN_REVIEW).expect("issue");
    fs::write(path.join("a.txt"), "one\n").expect("source");
    git(&path, &["init", "-q", "-b", "main"]);
    git(&path, &["add", "."]);
    git(&path, &["commit", "-q", "-m", "init"]);
    git(&path, &["checkout", "-q", "-b", "1-first-task"]);
    fs::write(path.join("a.txt"), "two\n").expect("change");
    git(&path, &["commit", "-q", "-am", "agent work"]);
    git(&path, &["checkout", "-q", "main"]);
    path
}

fn branch_exists(path: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            "refs/heads/1-first-task",
        ])
        .status()
        .expect("git")
        .success()
}

#[tokio::test]
async fn discarding_removes_the_worktree_and_branch_and_returns_review_to_main() {
    let path = repo_with_task();
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/review",
        json!({ "branch": "1-first-task" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, task) = write_on(
        &app,
        Method::POST,
        "/api/tasks/local%3A1/discard",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{task}");
    assert_eq!(task["status"], "archived");
    assert!(!branch_exists(&path));
    let (_, review) = get_on(&app, "/api/review").await;
    assert_eq!(review["active"], serde_json::Value::Null, "{review}");
}

#[tokio::test]
async fn merging_over_uncommitted_changes_on_main_is_a_typed_refusal_and_the_task_stays_in_review()
{
    let path = repo_with_task();
    fs::write(path.join("a.txt"), "dirty\n").expect("dirty");
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    let (status, body) =
        write_on(&app, Method::POST, "/api/tasks/local%3A1/merge", json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "main_dirty");
    assert_eq!(body["files"], json!(["a.txt"]));
    let (_, tasks) = get_on(&app, "/api/tasks").await;
    let task = tasks
        .as_array()
        .expect("tasks")
        .iter()
        .find(|task| task["key"] == "local:1")
        .expect("task");
    assert_eq!(task["status"], "in_review");
}
