use super::*;
use fluid_core::{MarkKind, ReviewStateOp, ReviewStatus, apply_review_ops, build_review_response};
use std::{
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let dir = std::env::temp_dir().join(format!(
        "fluid-review-state-{tag}-{nanos}-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn key() -> ReviewKey {
    ReviewKey {
        project: "p".into(),
        repo: ".".into(),
        base: "main".into(),
        branch: "feature/odd name".into(),
    }
}

fn git_in(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?} failed");
}

/// A repo with `a.txt` and `b.txt` on `main`, then a branch that edits `a`, deletes `b`, adds `c`.
fn reviewed_repo() -> PathBuf {
    let dir = temp_dir("repo");
    git_in(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("a.txt"), "one\n").expect("a");
    fs::write(dir.join("b.txt"), "two\n").expect("b");
    git_in(&dir, &["add", "."]);
    git_in(&dir, &["commit", "-q", "-m", "init"]);
    git_in(&dir, &["checkout", "-q", "-b", "feature"]);
    fs::write(dir.join("a.txt"), "one edited\n").expect("a");
    fs::remove_file(dir.join("b.txt")).expect("rm");
    fs::write(dir.join("c.txt"), "new\n").expect("c");
    dir
}

#[test]
fn sha256_is_pinned_and_differs_from_git_hash_object() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let dir = temp_dir("pin");
    fs::write(dir.join("f"), b"abc").expect("f");
    let output = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["hash-object", "f"])
        .output()
        .expect("git");
    let git_id = String::from_utf8(output.stdout).expect("utf8");
    assert_ne!(git_id.trim(), sha256_hex(b"abc"));
    assert_eq!(git_id.trim(), "f2ba8f84ab5c1bce84a7b441cb1959cfc7093b7f");
}

#[test]
fn the_file_name_is_the_hash_of_the_nul_joined_key() {
    let root = Path::new("/p");
    let name = state_file(root, &key());
    let expected = sha256_hex(b"p\0.\0main\0feature/odd name");
    assert_eq!(
        name,
        root.join(format!(".fluid-coding/reviews/{expected}.json"))
    );
}

#[test]
fn save_then_load_round_trips_and_a_missing_file_is_empty() {
    let root = temp_dir("rt");
    let first = load(&root, &key(), 1).expect("load");
    assert_eq!(first.state, StoredState::empty(key()));
    assert!(!first.recovered);
    let mut state = first.state;
    state.revision = 4;
    save(&root, &state).expect("save");
    let again = load(&root, &key(), 2).expect("load");
    assert_eq!(again.state.revision, 4);
}

#[test]
fn a_corrupt_file_is_renamed_aside_and_the_state_starts_empty() {
    let root = temp_dir("corrupt");
    let path = state_file(&root, &key());
    fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    fs::write(&path, "{ not json").expect("write");
    let loaded = load(&root, &key(), 1234).expect("load");
    assert!(loaded.recovered);
    assert_eq!(loaded.state.revision, 0);
    assert!(!path.exists());
    let aside = PathBuf::from(format!("{}.corrupt-1234", path.display()));
    assert_eq!(fs::read_to_string(aside).expect("aside"), "{ not json");
}

#[test]
fn a_file_holding_another_key_is_corrupt() {
    let root = temp_dir("keymix");
    let other = ReviewKey {
        branch: "other".into(),
        ..key()
    };
    let mut state = StoredState::empty(other);
    state.revision = 9;
    let path = state_file(&root, &key());
    fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    fs::write(&path, serde_json::to_string(&state).expect("json")).expect("write");
    let loaded = load(&root, &key(), 5).expect("load");
    assert!(loaded.recovered);
    assert_eq!(loaded.state.revision, 0);
}

#[test]
fn a_newer_version_is_refused_and_left_untouched() {
    let root = temp_dir("newer");
    let path = state_file(&root, &key());
    fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    let body = r#"{"version":2,"future":true}"#;
    fs::write(&path, body).expect("write");
    let error = load(&root, &key(), 1).expect_err("refused");
    assert!(matches!(
        error,
        ReviewStateError::Unsupported { version: 2, .. }
    ));
    assert_eq!(fs::read_to_string(&path).expect("kept"), body);
}

#[test]
fn concurrent_writers_never_corrupt_the_file() {
    let root = temp_dir("race");
    let threads: Vec<_> = (0..8)
        .map(|n| {
            let root = root.clone();
            std::thread::spawn(move || {
                for round in 0..20 {
                    let mut state = StoredState::empty(key());
                    state.revision = n * 100 + round;
                    save(&root, &state).expect("save");
                    assert!(!load(&root, &key(), 1).expect("load").recovered);
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("thread");
    }
    let dir = state_file(&root, &key())
        .parent()
        .expect("dir")
        .to_path_buf();
    let names: Vec<_> = fs::read_dir(dir).expect("dir").flatten().collect();
    assert_eq!(names.len(), 1, "no temp or corrupt file is left");
}

#[test]
fn quoted_paths_are_hashed_and_non_files_are_skipped_not_read_as_deleted() {
    let repo = reviewed_repo();
    fs::write(repo.join("caf\u{e9} \"q\".txt"), "odd\n").expect("odd name");
    // An untracked directory with a nested file is listed by file, never as a directory.
    fs::create_dir_all(repo.join("dir")).expect("dir");
    fs::write(repo.join("dir/inner.txt"), "in\n").expect("inner");
    // A nested repository shows up as a gitlink-like directory entry: skipped, with a warning.
    let nested = repo.join("nested");
    fs::create_dir_all(&nested).expect("nested");
    git_in(&nested, &["init", "-q"]);
    fs::write(nested.join("f"), "x").expect("f");
    git_in(&nested, &["add", "f"]);
    git_in(&nested, &["commit", "-q", "-m", "n"]);
    let files = change_set(&repo, "main").expect("changes");
    assert_eq!(
        files["caf\u{e9} \"q\".txt"],
        Some(sha256_hex(b"odd\n")),
        "{files:?}"
    );
    assert!(files.contains_key("dir/inner.txt"));
    assert!(!files.contains_key("nested/"), "{files:?}");
    assert!(!files.contains_key("nested"), "{files:?}");
    assert!(
        files
            .values()
            .all(|hash| hash.is_some() || files.contains_key("b.txt"))
    );
    assert_eq!(files["b.txt"], None, "a deleted file is still deleted");
}

#[test]
fn the_change_set_hashes_edits_adds_and_marks_deletions() {
    let repo = reviewed_repo();
    let files = change_set(&repo, "main").expect("changes");
    let paths: Vec<_> = files.keys().map(String::as_str).collect();
    assert_eq!(paths, ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(files["a.txt"], Some(sha256_hex(b"one edited\n")));
    assert_eq!(files["b.txt"], None);
    assert_eq!(files["c.txt"], Some(sha256_hex(b"new\n")));
    assert!(head_commit(&repo).is_some_and(|head| head.len() == 40));
}

#[test]
fn an_edited_file_reads_changed_and_its_mark_stays_in_the_file() {
    let repo = reviewed_repo();
    let root = temp_dir("edit");
    let mut state = load(&root, &key(), 1).expect("load").state;
    let files = change_set(&repo, "main").expect("changes");
    let ops = [
        ReviewStateOp::Mark {
            path: "a.txt".into(),
            kind: MarkKind::Viewed,
        },
        ReviewStateOp::Mark {
            path: "b.txt".into(),
            kind: MarkKind::Skimmed,
        },
    ];
    apply_review_ops(&mut state, &ops, &files, "2026-12-07T09:00:00Z", None).expect("apply");
    save(&root, &state).expect("save");

    fs::write(repo.join("a.txt"), "edited again\n").expect("edit");
    fs::write(repo.join("b.txt"), "back from the dead\n").expect("restore");
    let stored = load(&root, &key(), 2).expect("load").state;
    let files = change_set(&repo, "main").expect("changes");
    let response = build_review_response(&stored, false, &files, None);
    let status = |path: &str| {
        response
            .files
            .iter()
            .find(|file| file.path == path)
            .map(|file| file.status)
    };
    assert_eq!(status("a.txt"), Some(ReviewStatus::Changed));
    assert_eq!(status("b.txt"), Some(ReviewStatus::Changed));
    assert_eq!(status("c.txt"), Some(ReviewStatus::Unviewed));
    assert_eq!(stored.marks.len(), 2, "the marks are still stored");
}

#[test]
fn a_mark_whose_path_left_the_change_set_is_an_orphan_and_kept() {
    let repo = reviewed_repo();
    let root = temp_dir("orphan");
    let mut state = load(&root, &key(), 1).expect("load").state;
    let files = change_set(&repo, "main").expect("changes");
    let mark = [ReviewStateOp::Mark {
        path: "c.txt".into(),
        kind: MarkKind::Viewed,
    }];
    apply_review_ops(&mut state, &mark, &files, "t", None).expect("apply");
    save(&root, &state).expect("save");
    fs::remove_file(repo.join("c.txt")).expect("rm");
    let files = change_set(&repo, "main").expect("changes");
    let stored = load(&root, &key(), 2).expect("load").state;
    let response = build_review_response(&stored, false, &files, None);
    assert_eq!(response.orphans.len(), 1);
    assert_eq!(response.orphans[0].path, "c.txt");
    assert!(stored.marks.contains_key("c.txt"));
}
