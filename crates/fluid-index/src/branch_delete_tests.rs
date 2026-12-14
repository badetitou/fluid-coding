use super::*;
use crate::worktree::start_task_worktree;
use fluid_core::DeleteRefusal;
use serde_json::json;
use std::{fs, path::Path, process::Command, time::SystemTime};

fn temp_repo(tag: &str) -> (PathBuf, Project) {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fluid-branchdel-{tag}-{nanos}"));
    fs::create_dir_all(&dir).expect("temp dir");
    git(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("a.txt"), "one\n").expect("write");
    git(&dir, &["add", "a.txt"]);
    commit(&dir, "init");
    let project: Project = serde_json::from_value(json!({
        "id": "t", "name": "t", "workspaceRoot": dir.to_string_lossy(),
        "repos": [{ "key": "r", "path": "." }], "activeRepo": "r",
    }))
    .expect("project");
    (dir, project)
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?} failed");
}

fn commit(dir: &Path, message: &str) {
    git(
        dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-q",
            "-am",
            message,
        ],
    );
}

fn branch_exists(dir: &Path, branch: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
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

/// A task branch with one commit the base does not have, checked out in its own worktree.
fn task_worktree(project: &Project) -> PathBuf {
    let started = start_task_worktree(project, "local:7", "7-work", None).expect("worktree");
    fs::write(started.path.join("a.txt"), "two\n").expect("write");
    git(
        &started.path,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-q",
            "-am",
            "agent work",
        ],
    );
    started.path
}

#[test]
fn preview_lists_unmerged_commits_and_uncommitted_changes() {
    let (dir, project) = temp_repo("preview");
    let worktree = task_worktree(&project);
    fs::write(worktree.join("b.txt"), "new\n").expect("write");

    let preview = preview_branch_delete(&project, "main", "7-work").expect("preview");
    assert_eq!(preview.worktree_path, Some(worktree));
    assert_eq!(preview.uncommitted, ["b.txt"]);
    assert_eq!(preview.uncommitted_count, 1);
    assert_eq!(preview.unmerged_count, 1);
    assert!(
        preview.unmerged[0].ends_with("agent work"),
        "{:?}",
        preview.unmerged
    );
    assert!(branch_exists(&dir, "7-work"), "preview changes nothing");
}

#[test]
fn delete_removes_the_branch_and_its_dirty_worktree() {
    let (dir, project) = temp_repo("delete");
    let worktree = task_worktree(&project);
    fs::write(worktree.join("b.txt"), "unsaved\n").expect("write");

    let deleted = delete_branch(&project, "main", "7-work").expect("delete");
    assert_eq!(
        deleted,
        BranchDeleted {
            branch: "7-work".into(),
            worktree_removed: true
        }
    );
    assert!(!worktree.exists(), "worktree directory removed");
    assert!(!branch_exists(&dir, "7-work"), "local branch removed");
    assert!(dir.join("a.txt").exists(), "main checkout untouched");
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn delete_removes_a_branch_without_a_worktree() {
    let (dir, project) = temp_repo("plain");
    git(&dir, &["branch", "spike"]);

    let deleted = delete_branch(&project, "main", "spike").expect("delete");
    assert!(!deleted.worktree_removed);
    assert!(!branch_exists(&dir, "spike"));
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn refuses_the_base_branch_and_leaves_it_in_place() {
    let (dir, project) = temp_repo("base");
    let error = delete_branch(&project, "main", "main").expect_err("refused");
    assert!(matches!(
        error,
        BranchDeleteError::Refused {
            reason: DeleteRefusal::BaseBranch,
            ..
        }
    ));
    assert!(branch_exists(&dir, "main"));
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn refuses_the_branch_checked_out_in_the_main_checkout() {
    let (dir, project) = temp_repo("checked-out");
    git(&dir, &["checkout", "-q", "-b", "spike"]);
    let error = delete_branch(&project, "main", "spike").expect_err("refused");
    assert!(matches!(
        error,
        BranchDeleteError::Refused {
            reason: DeleteRefusal::CheckedOutInMain,
            ..
        }
    ));
    assert!(branch_exists(&dir, "spike"));
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn refuses_a_branch_that_does_not_exist() {
    let (dir, project) = temp_repo("unknown");
    let error = delete_branch(&project, "main", "ghost").expect_err("unknown");
    assert_eq!(error, BranchDeleteError::UnknownBranch("ghost".into()));
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn a_locked_worktree_fails_and_keeps_both_the_worktree_and_the_branch() {
    let (dir, project) = temp_repo("locked");
    let worktree = task_worktree(&project);
    git(
        &dir,
        &[
            "worktree",
            "lock",
            "--reason",
            "in use",
            worktree.to_str().expect("utf8"),
        ],
    );

    let error = delete_branch(&project, "main", "7-work").expect_err("locked");
    assert!(matches!(error, BranchDeleteError::Git(_)), "{error:?}");
    assert!(worktree.exists(), "locked worktree kept");
    assert!(branch_exists(&dir, "7-work"), "branch kept");
    fs::remove_dir_all(dir).expect("cleanup");
}
