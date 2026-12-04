use super::*;
use serde_json::json;
use std::{fs, process::Command, time::SystemTime};

fn git(dir: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("git").arg("-C").arg(dir).args(args).output()
}

fn temp_repo(tag: &str) -> (PathBuf, Project) {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fluid-worktree-{tag}-{nanos}"));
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

#[test]
fn creates_a_worktree_without_touching_a_dirty_main_checkout() {
    let (dir, project) = temp_repo("create");
    fs::write(dir.join("a.txt"), "dirty\n").expect("write");
    let started = start_task_worktree(&project, "local:1", "1-work").expect("worktree");
    assert_eq!(started.branch, "1-work");
    assert!(started.created);
    assert!(!started.reused);
    assert!(started.path.join("a.txt").exists());
    let head = git(&started.path, &["rev-parse", "--abbrev-ref", "HEAD"]).expect("head");
    assert_eq!(String::from_utf8_lossy(&head.stdout).trim(), "1-work");
    let status = git(&dir, &["status", "--porcelain", "--untracked-files=no"]).expect("status");
    assert_eq!(String::from_utf8_lossy(&status.stdout), " M a.txt\n");
    assert_eq!(
        git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"])
            .expect("main head")
            .stdout,
        b"main\n"
    );
}

#[test]
fn reuses_the_worktree_for_the_same_task() {
    let (_dir, project) = temp_repo("reuse");
    let first = start_task_worktree(&project, "local:2", "2-work").expect("first");
    let second = start_task_worktree(&project, "local:2", "2-work").expect("second");
    assert_eq!(first.path, second.path);
    assert!(second.reused);
    assert!(!second.created);
}

#[test]
fn rejects_invalid_branch_names() {
    let (_dir, project) = temp_repo("name");
    assert_eq!(
        start_task_worktree(&project, "local:3", "bad..name"),
        Err(WorktreeStartError::InvalidName("bad..name".into()))
    );
}

#[test]
fn rejects_a_missing_active_repo() {
    let dir = std::env::temp_dir().join(format!(
        "fluid-worktree-empty-{}",
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    let project: Project = serde_json::from_value(json!({
        "id": "t", "name": "t", "workspaceRoot": dir, "repos": [], "activeRepo": "r",
    }))
    .expect("project");
    assert_eq!(
        start_task_worktree(&project, "local:4", "4-work"),
        Err(WorktreeStartError::NoActiveRepo)
    );
}

#[test]
fn existing_worktree_is_none_before_start_and_matches_the_started_path_after() {
    let (_dir, project) = temp_repo("existing");
    assert_eq!(existing_task_worktree(&project, "local:1"), None);
    let started = start_task_worktree(&project, "local:1", "1-work").expect("worktree");
    assert_eq!(
        existing_task_worktree(&project, "local:1"),
        Some(started.path)
    );
    assert_eq!(existing_task_worktree(&project, "local:2"), None);
}
