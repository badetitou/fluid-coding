//! The attacks and accidents a "verified" label must survive: forged base results, hidden files, flaky or
//! broken tests, and a request that goes away halfway.

use super::*;

#[tokio::test]
async fn a_hidden_file_cannot_make_the_branch_fail_where_the_base_passes() {
    let repo = repo();
    // The visible test fails only where the ignored helper exists, i.e. only on the branch.
    let forged = Behaviour::Write(vec![
        ("tests/f_test.sh", "[ ! -e tests/h_ignored.sh ]\n"),
        ("tests/h_ignored.sh", "true\n"),
    ]);
    let (agents, _) = source(Some(forged));
    let out = verify(&env(&repo, SH, 3, 30), &agents, vec![candidate("a", false)]).await;
    assert_ne!(out[0].state, FindingState::Verified, "{}", out[0].reason);
    assert!(out[0].reason.contains(".gitignore"), "{}", out[0].reason);
    assert_clean(&repo);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn an_agent_cannot_write_the_base_result_through_the_sibling_directory() {
    let repo = repo();
    // `false` fails on the branch; the agent also writes a passing copy where a sibling `base` directory
    // would be. The real base has an opaque name and exists only after the turn, so the copy is inert.
    let forged = Behaviour::Write(vec![
        ("tests/f_test.sh", "false\n"),
        ("../base/tests/f_test.sh", "true\n"),
    ]);
    let (agents, _) = source(Some(forged));
    let out = verify(&env(&repo, SH, 3, 30), &agents, vec![candidate("a", false)]).await;
    assert_ne!(out[0].state, FindingState::Verified, "{}", out[0].reason);
    assert!(
        out[0].reason.contains("fails on the base too"),
        "{}",
        out[0].reason
    );
    assert_clean(&repo);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn a_failure_that_does_not_repeat_is_flaky_not_evidence() {
    let repo = repo();
    let marker = repo
        .join("..")
        .join(format!("flaky-{}", std::process::id()));
    let script = format!(
        "[ -e {m} ] && exit 0; touch {m}; exit 1",
        m = marker.display()
    );
    let (agents, _) = source(Some(writes("true\n")));
    let command = ["sh", "-c", script.as_str(), "x", "{tests}"];
    let out = verify(
        &env(&repo, &command, 3, 30),
        &agents,
        vec![candidate("a", true)],
    )
    .await;
    assert_eq!(out[0].state, FindingState::Grounded, "{}", out[0].reason);
    assert!(out[0].reason.contains("flaky"), "{}", out[0].reason);
    let _ = fs::remove_file(marker);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn a_test_that_does_not_build_is_not_evidence() {
    let repo = repo();
    let (agents, _) = source(Some(writes("true\n")));
    let command = [
        "sh",
        "-c",
        "echo 'SyntaxError: bad' >&2; exit 1",
        "x",
        "{tests}",
    ];
    let out = verify(
        &env(&repo, &command, 3, 30),
        &agents,
        vec![candidate("a", false)],
    )
    .await;
    assert_eq!(out[0].state, FindingState::Unverified);
    assert!(
        out[0].reason.contains("does not build or load"),
        "{}",
        out[0].reason
    );
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn a_dropped_request_leaves_no_worktree_and_no_agent_behind() {
    let repo = repo();
    let (agents, calls) = source(Some(Behaviour::Hang));
    let run_env = env(&repo, SH, 3, 60);
    let task =
        tokio::spawn(async move { verify(&run_env, &agents, vec![candidate("a", false)]).await });
    while calls.load(Ordering::SeqCst) == 0 {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let listed = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["worktree", "list"])
        .output()
        .expect("list");
    assert!(
        String::from_utf8_lossy(&listed.stdout).lines().count() > 1,
        "a scratch worktree exists mid-run"
    );
    task.abort();
    assert!(task.await.is_err(), "the run was cancelled");
    assert_clean(&repo);
    fs::remove_dir_all(repo).expect("cleanup");
}
