use std::{
    ffi::OsStr,
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

use fluid_core::GitError;

use super::*;

static NEXT: AtomicU32 = AtomicU32::new(0);

fn repo() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fluid-git-runner-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    run(&dir, &["init", "-q", "-b", "main"]).expect("init");
    run(
        &dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "init",
        ],
    )
    .expect("commit");
    dir
}

#[test]
fn a_zero_exit_returns_stdout_text_and_lines() {
    let dir = repo();
    assert_eq!(
        line(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]).expect("git"),
        Some("main".into())
    );
    assert_eq!(
        lines(&dir, &["status", "--porcelain"]).expect("git"),
        Vec::<String>::new()
    );
    assert_eq!(
        line(&dir, &["status", "--porcelain"]).expect("git"),
        None,
        "empty output is None"
    );
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn a_non_zero_exit_is_a_typed_error_that_carries_stderr() {
    let dir = repo();
    // git's wording follows the locale; the rejected name is in every translation.
    let error = text(&dir, &["check-ref-format", "--branch", "bad..name"]).expect_err("fails");
    match &error {
        GitError::Failed {
            args, code, stderr, ..
        } => {
            assert_eq!(args, "check-ref-format --branch bad..name");
            assert_eq!(*code, Some(128));
            assert!(stderr.contains("bad..name"), "{stderr}");
            assert_eq!(stderr, stderr.trim(), "stderr is trimmed");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(error.to_string().contains("bad..name"), "{error}");
    assert!(!error.is_unavailable());
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn succeeds_reports_the_exit_status_without_an_error() {
    let dir = repo();
    assert!(succeeds(&dir, &["status"]).expect("git"));
    assert!(
        !succeeds(
            &dir,
            &["rev-parse", "--verify", "--quiet", "refs/heads/nope"]
        )
        .expect("git")
    );
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn an_empty_stderr_falls_back_to_stdout_then_to_the_command() {
    let with_stdout = GitError::Failed {
        args: "merge x".into(),
        code: Some(1),
        stderr: String::new(),
        stdout: "CONFLICT in a.txt".into(),
    };
    assert_eq!(with_stdout.to_string(), "CONFLICT in a.txt");
    let silent = GitError::Failed {
        args: "branch -D x".into(),
        code: Some(1),
        stderr: String::new(),
        stdout: String::new(),
    };
    assert_eq!(silent.to_string(), "`git branch -D x` exited with status 1");
}

#[test]
fn a_missing_binary_is_a_spawn_error() {
    let dir = repo();
    let error = exec(
        Some(OsStr::new("fluid-no-such-git-binary")),
        &dir,
        &["status"],
        &[],
    )
    .expect_err("no such program");
    assert!(error.is_unavailable(), "{error:?}");
    assert!(
        error.to_string().starts_with("git could not start"),
        "{error}"
    );
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn only_a_false_answer_means_an_invalid_branch_name() {
    let dir = repo();
    assert!(valid_branch_name(None, &dir, "ok-name").expect("git"));
    assert!(!valid_branch_name(None, &dir, "bad..name").expect("git"));
    let missing = Some(OsStr::new("fluid-no-such-git-binary"));
    let error = valid_branch_name(missing, &dir, "ok-name").expect_err("git is missing");
    assert!(error.is_unavailable(), "{error:?}");
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn a_missing_directory_is_a_non_zero_exit_not_a_spawn_failure() {
    let missing = std::env::temp_dir().join("fluid-git-runner-definitely-missing");
    let error = text(&missing, &["status"]).expect_err("no directory");
    match &error {
        GitError::Failed { code, stderr, .. } => {
            assert_eq!(*code, Some(128));
            assert!(!stderr.is_empty(), "git says why");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(!error.is_unavailable());
}

#[test]
fn git_gets_no_stdin_so_a_read_cannot_block() {
    let dir = repo();
    // With stdin closed, `--stdin` reads an empty file at once and hashes it.
    let hash = text(&dir, &["hash-object", "--stdin"]).expect("hash");
    assert_eq!(hash.trim(), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn credentials_in_url_arguments_are_redacted_from_logs_and_errors() {
    assert_eq!(
        redact("https://user:secret@example.com/o/r.git"),
        "https://***@example.com/o/r.git"
    );
    assert_eq!(
        redact("https://example.com/o@r.git"),
        "https://example.com/o@r.git"
    );
    assert_eq!(redact("refs/heads/main"), "refs/heads/main");
    let dir = repo();
    let error = text(
        &dir,
        &["ls-remote", "https://user:secret@127.0.0.1:1/nope.git"],
    )
    .expect_err("unreachable");
    assert!(!error.to_string().contains("secret"), "{error}");
    let GitError::Failed { args, .. } = &error else {
        panic!("expected Failed, got {error:?}");
    };
    assert!(!args.contains("secret"), "{args}");
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn arguments_reach_git_literally_with_no_shell() {
    let dir = repo();
    for hostile in ["$(echo hi)", "; rm -rf /", "`id` x", "a && b", "*"] {
        let error = text(&dir, &["check-ref-format", "--branch", hostile]).expect_err("invalid");
        let GitError::Failed { stderr, .. } = &error else {
            panic!("expected Failed, got {error:?}");
        };
        // git echoes the argument it received: it is the text we sent, not its expansion.
        assert!(stderr.contains(hostile), "{hostile}: {stderr}");
    }
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn environment_variables_reach_the_child() {
    let dir = repo();
    let value = text_with(
        &dir,
        &["config", "--get", "fluid.runner"],
        &[
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", "fluid.runner"),
            ("GIT_CONFIG_VALUE_0", "from-env"),
        ],
    )
    .expect("git config");
    assert_eq!(value.trim(), "from-env");
    fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn text_refuses_output_that_is_not_utf8_and_lossy_reads_it() {
    let dir = repo();
    // A tracked file named with a non-UTF-8 byte cannot be written portably; a blob can.
    let blob = dir.join("latin1.txt");
    fs::write(&blob, [0x63, 0x61, 0x66, 0xe9, b'\n']).expect("write");
    let path = blob.to_string_lossy().into_owned();
    let hash = text(&dir, &["hash-object", "-w", &path])
        .expect("hash")
        .trim()
        .to_string();
    let error = text(&dir, &["cat-file", "blob", &hash]).expect_err("not utf-8");
    assert!(matches!(error, GitError::NotUtf8 { .. }), "{error:?}");
    let lossy = text_lossy(&dir, &["cat-file", "blob", &hash]).expect("lossy");
    assert!(lossy.starts_with("caf"), "{lossy}");
    fs::remove_dir_all(dir).expect("cleanup");
}
