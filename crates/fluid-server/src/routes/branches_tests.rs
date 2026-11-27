use crate::routes::test_support::{get_on, write_on};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

/// A configured repo on `main` with a `1-first-task` branch that has one commit the base lacks.
fn repo_with_branch() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("fluid-branches-{nanos}-{}", std::process::id()));
    fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
    fs::write(
        path.join(".fluid-coding/project.json"),
        json!({
            "version": 1,
            "id": "branches-one",
            "name": "Branches one",
            "repos": [{ "key": "app", "path": "." }],
        })
        .to_string(),
    )
    .expect("manifest");
    fs::write(path.join("a.txt"), "one\n").expect("source");
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "init"]);
    git(&["checkout", "-q", "-b", "1-first-task"]);
    fs::write(path.join("a.txt"), "two\n").expect("change");
    git(&["commit", "-q", "-am", "agent work"]);
    git(&["checkout", "-q", "main"]);
    path
}

fn branch_exists(path: &PathBuf, branch: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ])
        .status()
        .expect("git")
        .success()
}

#[tokio::test]
async fn deletes_a_branch_with_its_worktree_and_leaves_the_main_checkout_alone() {
    let path = repo_with_branch();
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    // Reviewing the branch creates its worktree, the one the selector deletes.
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/review",
        json!({ "branch": "1-first-task" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, preview) = get_on(&app, "/api/branches/delete-preview?branch=1-first-task").await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["unmergedCount"], 1, "{preview}");
    assert_eq!(preview["uncommittedCount"], 0, "{preview}");

    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/branches/delete",
        json!({ "branch": "1-first-task" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({ "branch": "1-first-task", "worktreeRemoved": true })
    );
    assert!(!branch_exists(&path, "1-first-task"));

    let (_, review) = get_on(&app, "/api/review").await;
    assert!(
        review["options"].to_string().contains("\"main\""),
        "main still listed: {review}"
    );
    assert!(
        !review["options"].to_string().contains("1-first-task"),
        "{review}"
    );
    assert_eq!(
        review["active"],
        Value::Null,
        "review fell back to the main checkout"
    );
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn refuses_the_main_branch_with_a_conflict_and_keeps_it() {
    let path = repo_with_branch();
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/branches/delete",
        json!({ "branch": "main" }),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(
        body["error"]
            .as_str()
            .unwrap_or_default()
            .contains("base branch"),
        "{body}"
    );
    assert!(branch_exists(&path, "main"));

    let (_, review) = get_on(&app, "/api/review").await;
    let main = review["options"]
        .as_array()
        .and_then(|options| options.iter().find(|option| option["branch"] == "main"))
        .expect("main option");
    assert!(main["deleteBlocker"].is_string(), "{review}");
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn an_unknown_branch_is_not_found() {
    let path = repo_with_branch();
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/branches/delete",
        json!({ "branch": "ghost" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn a_locked_worktree_is_reported_and_nothing_is_deleted() {
    let path = repo_with_branch();
    let app = crate::app(crate::AppState::try_new_in(path.clone()).expect("state"));
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/review",
        json!({ "branch": "1-first-task" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, review) = get_on(&app, "/api/review").await;
    let worktree = review["active"]["path"]
        .as_str()
        .expect("worktree path")
        .to_string();
    let locked = Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["worktree", "lock", "--reason", "in use", &worktree])
        .status()
        .expect("git");
    assert!(locked.success());

    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/branches/delete",
        json!({ "branch": "1-first-task" }),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    // git words its refusal in the user's locale, so only the error class is asserted.
    assert!(
        body["error"]
            .as_str()
            .unwrap_or_default()
            .starts_with("git failed"),
        "{body}"
    );
    assert!(branch_exists(&path, "1-first-task"));
    assert!(PathBuf::from(&worktree).is_dir());
    fs::remove_dir_all(path).expect("cleanup");
}
