use super::*;
use serde_json::json;
use std::{fs, process::Command};

fn temp_repo(tag: &str) -> (std::path::PathBuf, Project) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fluid-branch-{tag}-{nanos}"));
    fs::create_dir_all(&dir).expect("temp dir");
    let run = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?} failed");
    };
    run(&["init", "-q", "-b", "main"]);
    fs::write(dir.join("a.txt"), "one\n").expect("write");
    run(&["add", "a.txt"]);
    run(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.com",
        "commit",
        "-q",
        "-m",
        "init",
    ]);
    let project: Project = serde_json::from_value(json!({
        "id": "t",
        "name": "t",
        "workspaceRoot": dir.to_string_lossy(),
        "repos": [{ "key": "r", "path": "." }],
        "activeRepo": "r",
    }))
    .expect("project");
    (dir, project)
}

fn current(dir: &std::path::Path) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .expect("git");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

#[test]
fn creates_the_branch_from_head_when_it_is_missing() {
    let (dir, project) = temp_repo("create");
    let start = start_branch(&project, "12-add-task").expect("branch");
    assert_eq!(
        start,
        BranchStart {
            branch: "12-add-task".into(),
            created: true
        }
    );
    assert_eq!(current(&dir), "12-add-task");
}

#[test]
fn switches_to_an_existing_branch_without_recreating_it() {
    let (dir, project) = temp_repo("switch");
    start_branch(&project, "feature").expect("create");
    Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["switch", "-q", "main"])
        .status()
        .expect("git");
    let start = start_branch(&project, "feature").expect("switch");
    assert!(!start.created);
    assert_eq!(current(&dir), "feature");
}

#[test]
fn refuses_to_run_over_uncommitted_changes() {
    let (dir, project) = temp_repo("dirty");
    fs::write(dir.join("a.txt"), "two\n").expect("write");
    assert_eq!(start_branch(&project, "next"), Err(BranchStartError::Dirty));
    assert_eq!(current(&dir), "main");
}

#[test]
fn a_failing_git_status_is_an_error_not_a_clean_tree() {
    let (dir, project) = temp_repo("status");
    fs::write(dir.join(".git/index"), "not an index").expect("corrupt the index");
    let error = start_branch(&project, "next").expect_err("status fails");
    assert!(matches!(error, BranchStartError::Git(_)), "{error:?}");
    assert_eq!(current(&dir), "main", "no branch was created");
}

#[test]
fn rejects_names_git_would_refuse() {
    let (_dir, project) = temp_repo("name");
    assert_eq!(
        start_branch(&project, "bad..name"),
        Err(BranchStartError::InvalidName("bad..name".into()))
    );
}
