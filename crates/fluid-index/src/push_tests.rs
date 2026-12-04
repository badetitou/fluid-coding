use super::*;
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

fn git_ok(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?} failed");
}

/// A repo on `main` with a `work` branch, and optionally a bare `origin` to push to.
fn temp_repo(with_origin: bool) -> (PathBuf, PathBuf, Project) {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("fluid-push-{with_origin}-{nanos}"));
    let dir = root.join("repo");
    let remote = root.join("origin.git");
    fs::create_dir_all(&dir).expect("temp dir");
    git_ok(&dir, &["init", "-q", "-b", "main"]);
    git_ok(&dir, &["config", "user.name", "t"]);
    git_ok(&dir, &["config", "user.email", "t@example.com"]);
    fs::write(dir.join("a.txt"), "one\n").expect("write");
    git_ok(&dir, &["add", "-A"]);
    git_ok(&dir, &["commit", "-q", "-m", "init"]);
    git_ok(&dir, &["branch", "work"]);
    if with_origin {
        fs::create_dir_all(&remote).expect("remote dir");
        git_ok(&root, &["init", "-q", "--bare", "origin.git"]);
        git_ok(
            &dir,
            &["remote", "add", "origin", &remote.to_string_lossy()],
        );
    }
    let project: Project = serde_json::from_value(json!({
        "id": "t",
        "name": "t",
        "workspaceRoot": dir.to_string_lossy(),
        "repos": [{ "key": "r", "path": "." }],
        "activeRepo": "r",
    }))
    .expect("project");
    (dir, remote, project)
}

#[test]
fn pushes_the_branch_to_origin() {
    let (_, remote, project) = temp_repo(true);
    push_branch(&project, "work").expect("push");
    let status = Command::new("git")
        .arg("--git-dir")
        .arg(&remote)
        .args(["rev-parse", "--verify", "refs/heads/work"])
        .status()
        .expect("git");
    assert!(status.success(), "the branch reached the remote");
}

#[test]
fn a_missing_remote_reports_git_message() {
    let (_, _, project) = temp_repo(false);
    let error = push_branch(&project, "work").expect_err("no origin");
    assert!(matches!(error, PushError::Git(error) if error.to_string().contains("origin")));
}

#[test]
fn an_unknown_branch_is_refused_before_pushing() {
    let (_, _, project) = temp_repo(true);
    assert_eq!(
        push_branch(&project, "ghost"),
        Err(PushError::UnknownBranch("ghost".into()))
    );
}

#[test]
fn the_base_is_the_checked_out_branch() {
    let (_, _, project) = temp_repo(false);
    assert_eq!(pull_request_base(&project), "main");
}
