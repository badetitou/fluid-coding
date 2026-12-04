use super::*;
use crate::routes::test_support::get;
use axum::http::StatusCode;
use std::fs;

#[tokio::test]
async fn lists_no_branches_when_no_project_is_configured() {
    let (status, body) = get("/api/review").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, serde_json::json!({ "active": null, "options": [] }));
}

#[test]
fn branches_without_a_worktree_come_after_worktrees() {
    let worktrees = vec![WorktreeEntry {
        path: PathBuf::from("/repo"),
        branch: Some("main".into()),
        ahead: Some(0),
        is_main: true,
    }];
    let branches = vec!["main".to_string(), "spike".to_string()];
    let options = build_options(&worktrees, &branches, &[], None, "main");
    let kinds: Vec<(&str, &str)> = options
        .iter()
        .map(|option| (option.kind, option.branch.as_str()))
        .collect();
    assert_eq!(kinds, [("main", "main"), ("branch", "spike")]);
    assert!(options[0].current);
}

fn repo_with_branch(initial: &str) -> std::path::PathBuf {
    use std::{
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "fluid-review-{initial}-{nanos}-{}",
        std::process::id()
    ));
    fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
    fs::write(
        path.join(".fluid-coding/project.json"),
        serde_json::json!({
            "version": 1,
            "id": "review-one",
            "name": "Review one",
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
    git(&["init", "-q", "-b", initial]);
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "init"]);
    git(&["checkout", "-q", "-b", "1-first-task"]);
    fs::write(path.join("a.txt"), "two\n").expect("change");
    git(&["commit", "-q", "-am", "agent work"]);
    git(&["checkout", "-q", initial]);
    path
}

#[tokio::test]
async fn reviewing_a_branch_shows_its_committed_changes_until_main_is_back() {
    review_against("main").await;
}

#[tokio::test]
async fn a_master_repo_reviews_its_branches_against_master() {
    review_against("master").await;
}

async fn review_against(initial: &str) {
    use crate::routes::test_support::{get_on, write_on};
    use axum::http::Method;

    let path = repo_with_branch(initial);
    let state = crate::AppState::try_new_in(path.clone()).expect("state");
    let app = crate::app(state);

    let (status, body) = get_on(&app, "/api/changes").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["files"], serde_json::json!([]), "main is clean");
    assert_eq!(body["tree"], serde_json::json!([]));

    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/review",
        serde_json::json!({ "branch": "1-first-task" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["active"]["branch"], "1-first-task");
    assert_eq!(body["active"]["base"], initial);

    let (_, changes) = get_on(&app, "/api/changes").await;
    assert!(changes["files"].to_string().contains("a.txt"), "{changes}");

    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/review",
        serde_json::json!({ "branch": null }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["active"], serde_json::Value::Null);
    let (_, changes) = get_on(&app, "/api/changes").await;
    assert_eq!(changes["files"], serde_json::json!([]));
    fs::remove_dir_all(path).expect("cleanup");
}
