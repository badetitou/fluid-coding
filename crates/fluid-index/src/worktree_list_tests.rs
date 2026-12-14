use super::*;
use crate::worktree::start_task_worktree;
use serde_json::json;
use std::{fs, process::Command, time::SystemTime};

fn temp_repo(tag: &str) -> (PathBuf, Project) {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fluid-wtlist-{tag}-{nanos}"));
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
        "id": "t", "name": "t", "workspaceRoot": dir.to_string_lossy(),
        "repos": [{ "key": "r", "path": "." }], "activeRepo": "r",
    }))
    .expect("project");
    (dir, project)
}

#[test]
fn parses_branches_and_detached_heads() {
    let text =
        "worktree /r\nHEAD abc\nbranch refs/heads/main\n\nworktree /r/w\nHEAD def\ndetached\n";
    let entries = parse_porcelain(text);
    assert_eq!(entries.len(), 2);
    assert!(entries[0].is_main);
    assert_eq!(entries[0].branch.as_deref(), Some("main"));
    assert!(!entries[1].is_main);
    assert_eq!(entries[1].branch, None);
}

#[test]
fn lists_the_main_checkout_and_task_worktrees_with_ahead_counts() {
    let (_dir, project) = temp_repo("list");
    let started = start_task_worktree(&project, "local:7", "7-work", None).expect("worktree");
    fs::write(started.path.join("b.txt"), "two\n").expect("write");
    for args in [&["add", "b.txt"][..], &["commit", "-q", "-m", "two"][..]] {
        let status = Command::new("git")
            .arg("-C")
            .arg(&started.path)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .status()
            .expect("git");
        assert!(status.success());
    }
    let entries = list_worktrees(&project, "main").expect("list");
    assert_eq!(entries.len(), 2);
    assert!(entries[0].is_main);
    assert_eq!(entries[0].branch.as_deref(), Some("main"));
    assert_eq!(entries[0].ahead, Some(0));
    assert_eq!(entries[1].branch.as_deref(), Some("7-work"));
    assert_eq!(entries[1].ahead, Some(1));
    assert_eq!(
        linked_task_key(&entries[1].path, ["local:6", "local:7"]),
        Some("local:7")
    );
    assert_eq!(linked_task_key(&entries[0].path, ["local:7"]), None);
    assert_eq!(
        list_worktrees(&project, "nope").expect("list")[0].ahead,
        None
    );
}

#[test]
fn rejects_a_missing_active_repo() {
    let project: Project = serde_json::from_value(json!({
        "id": "t", "name": "t", "workspaceRoot": "/nonexistent", "repos": [], "activeRepo": "r",
    }))
    .expect("project");
    assert_eq!(
        list_worktrees(&project, "main"),
        Err(WorktreeListError::NoActiveRepo)
    );
}
