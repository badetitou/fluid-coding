use super::*;
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

/// A repo on `main` with one commit, plus a `work` branch that adds `b.txt`.
fn temp_repo(tag: &str) -> (PathBuf, Project) {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fluid-merge-{tag}-{nanos}"));
    fs::create_dir_all(&dir).expect("temp dir");
    let project: Project = serde_json::from_value(json!({
        "id": "t",
        "name": "t",
        "workspaceRoot": dir.to_string_lossy(),
        "repos": [{ "key": "r", "path": "." }],
        "activeRepo": "r",
    }))
    .expect("project");
    git_ok(&dir, &["init", "-q", "-b", "main"]);
    // The merge commit needs an identity; CI runners have none configured globally.
    git_ok(&dir, &["config", "user.name", "t"]);
    git_ok(&dir, &["config", "user.email", "t@example.com"]);
    fs::write(dir.join("a.txt"), "one\n").expect("write");
    commit(&dir, "init");
    git_ok(&dir, &["checkout", "-q", "-b", "work"]);
    fs::write(dir.join("b.txt"), "task\n").expect("write");
    commit(&dir, "task work");
    git_ok(&dir, &["checkout", "-q", "main"]);
    (dir, project)
}

fn commit(dir: &Path, message: &str) {
    git_ok(dir, &["add", "-A"]);
    git_ok(
        dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-q",
            "-m",
            message,
        ],
    );
}

fn git_ok(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?} failed");
}

fn stdout(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

#[test]
fn merges_the_task_branch_into_the_checked_out_branch() {
    let (dir, project) = temp_repo("merge");
    merge_branch(&project, "work").expect("merge");
    assert!(dir.join("b.txt").exists());
    assert_eq!(stdout(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "main");
    // --no-ff keeps a merge commit with two parents.
    assert_eq!(
        stdout(&dir, &["rev-list", "--parents", "-n", "1", "HEAD"])
            .split_whitespace()
            .count(),
        3
    );
}

#[test]
fn a_conflicting_merge_is_aborted_and_leaves_the_checkout_clean() {
    let (dir, project) = temp_repo("conflict");
    fs::write(dir.join("b.txt"), "main side\n").expect("write");
    commit(&dir, "main edits b");
    let error = merge_branch(&project, "work").expect_err("conflict");
    assert!(matches!(error, MergeError::Git(_)), "{error:?}");
    assert!(!dir.join(".git").join("MERGE_HEAD").exists());
    assert_eq!(stdout(&dir, &["status", "--porcelain"]), "");
    assert_eq!(
        fs::read_to_string(dir.join("b.txt")).expect("read"),
        "main side\n"
    );
}

#[test]
fn an_unknown_branch_is_refused_before_git_merges_anything() {
    let (dir, project) = temp_repo("unknown");
    let error = merge_branch(&project, "nope").expect_err("unknown");
    assert_eq!(error, MergeError::UnknownBranch("nope".to_string()));
    assert!(!dir.join("b.txt").exists());
}

#[test]
fn a_git_that_cannot_start_is_an_error_not_no_merge_in_progress() {
    let (dir, _project) = temp_repo("spawn");
    assert_eq!(merge_in_progress(None, &dir), Ok(false));
    let missing = Some(std::ffi::OsStr::new("fluid-no-such-git-binary"));
    let error = merge_in_progress(missing, &dir).expect_err("git is missing");
    assert!(error.is_unavailable(), "{error:?}");
}

#[test]
fn uncommitted_changes_on_main_are_listed_and_nothing_is_merged() {
    let (dir, project) = temp_repo("dirty");
    fs::write(dir.join("a.txt"), "edited\n").expect("write");
    let error = merge_branch(&project, "work").expect_err("dirty");
    assert_eq!(error, MergeError::DirtyMain(vec!["a.txt".to_string()]));
    assert!(!dir.join("b.txt").exists());
    assert_eq!(
        fs::read_to_string(dir.join("a.txt")).expect("read"),
        "edited\n"
    );
}
