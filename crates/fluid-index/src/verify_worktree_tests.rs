use std::{fs, path::Path, path::PathBuf, process::Command};

use super::*;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?}");
}

fn repo() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "fluid-scratch-{nanos}-{}-{seq}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("dir");
    git(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("a.txt"), "one\n").expect("a");
    git(&dir, &["add", "a.txt"]);
    git(&dir, &["commit", "-q", "-m", "init"]);
    dir
}

#[test]
fn a_scratch_worktree_is_detached_and_removed_on_drop() {
    let repo = repo();
    let path = scratch_root(&repo).join("run").join("branch");
    {
        let worktree = ScratchWorktree::add(&repo, &path, "main").expect("add");
        assert_eq!(
            fs::read_to_string(worktree.path().join("a.txt")).expect("a"),
            "one\n"
        );
        let listed = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["worktree", "list"])
            .output()
            .expect("list");
        assert!(String::from_utf8_lossy(&listed.stdout).contains("verify"));
    }
    assert!(!path.exists(), "dropped worktree is gone");
    let listed = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["worktree", "list"])
        .output()
        .expect("list");
    assert!(!String::from_utf8_lossy(&listed.stdout).contains("verify"));
    fs::remove_dir_all(repo).expect("cleanup");
}

#[test]
fn changed_files_name_new_and_edited_files() {
    let repo = repo();
    fs::write(repo.join("a.txt"), "two\n").expect("edit");
    fs::create_dir_all(repo.join("tests")).expect("dir");
    fs::write(repo.join("tests/new_test.sh"), "true\n").expect("new");
    let mut changed = changed_files(&repo).expect("status");
    changed.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(
        changed,
        vec![
            ChangedFile {
                path: "a.txt".into(),
                tracked: true,
                ignored: false
            },
            ChangedFile {
                path: "tests/new_test.sh".into(),
                tracked: false,
                ignored: false
            },
        ]
    );
    fs::remove_dir_all(repo).expect("cleanup");
}

#[test]
fn a_revision_that_looks_like_an_option_is_refused() {
    let repo = repo();
    assert!(resolve_commit(&repo, "--output=/tmp/x").is_err());
    assert!(resolve_commit(&repo, "nope").is_err());
    assert_eq!(resolve_commit(&repo, "main").expect("main").len(), 40);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[test]
fn sweep_removes_dead_and_own_runs_and_spares_a_live_other_process() {
    let repo = repo();
    let mut dead = Command::new("true").spawn().expect("spawn");
    let dead_pid = dead.id();
    dead.wait().expect("wait");
    let live_pid = std::os::unix::process::parent_id();
    let crashed = scratch_root(&repo)
        .join(format!("run-{dead_pid}"))
        .join("branch");
    let worktree = ScratchWorktree::add(&repo, &crashed, "main").expect("add");
    std::mem::forget(worktree); // a crash: the guard never runs
    let own = scratch_root(&repo).join(format!("run-{}", std::process::id()));
    let other = scratch_root(&repo).join(format!("run-{live_pid}"));
    fs::create_dir_all(&own).expect("own");
    fs::create_dir_all(&other).expect("other");
    sweep_scratch(&repo, &repo);
    assert!(
        !crashed.exists() && !own.exists(),
        "dead and own runs are swept"
    );
    assert!(other.exists(), "a live process's run is spared");
    let listed = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["worktree", "list"])
        .output()
        .expect("list");
    assert_eq!(
        String::from_utf8_lossy(&listed.stdout).lines().count(),
        1,
        "git's record is pruned"
    );
    fs::remove_dir_all(repo).expect("cleanup");
}

#[test]
fn an_ignored_file_is_listed_not_hidden() {
    let repo = repo();
    fs::write(repo.join(".gitignore"), "tests/*_ignored.sh\n").expect("ignore");
    git(&repo, &["add", ".gitignore"]);
    git(&repo, &["commit", "-q", "-m", "ignore"]);
    fs::create_dir_all(repo.join("tests")).expect("dir");
    fs::write(repo.join("tests/x_ignored.sh"), "true\n").expect("ignored");
    let changed = changed_files(&repo).expect("status");
    assert_eq!(
        changed,
        vec![ChangedFile {
            path: "tests/x_ignored.sh".into(),
            tracked: false,
            ignored: true
        }]
    );
    fs::remove_dir_all(repo).expect("cleanup");
}
