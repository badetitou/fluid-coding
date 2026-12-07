use super::*;

#[tokio::test]
async fn a_test_that_fails_on_the_branch_and_passes_on_the_base_verifies_even_without_an_anchor() {
    let repo = repo();
    let (agents, calls) = source(Some(writes("grep -q ok src.txt\n")));
    let out = verify(&env(&repo, SH, 3, 30), &agents, vec![candidate("a", false)]).await;
    assert_eq!(out[0].state, FindingState::Verified, "{}", out[0].reason);
    assert!(out[0].attempted && out[0].error.is_none());
    assert!(
        out[0].reason.contains("tests/f_test.sh"),
        "the reason names the test: {}",
        out[0].reason
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_clean(&repo);
    assert_eq!(
        fs::read_to_string(repo.join("src.txt")).expect("src"),
        "ok\n"
    );
    assert!(
        !repo.join("tests").exists(),
        "nothing was written in the user's checkout"
    );
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn a_test_that_does_not_separate_branch_and_base_is_not_evidence() {
    let repo = repo();
    for (text, why) in [
        ("true\n", "passes on the branch"),
        ("false\n", "fails on the base too"),
    ] {
        let (agents, _) = source(Some(writes(text)));
        let out = verify(
            &env(&repo, SH, 3, 30),
            &agents,
            vec![candidate("a", true), candidate("b", false)],
        )
        .await;
        assert_eq!(out[0].state, FindingState::Grounded, "{}", out[0].reason);
        assert_eq!(out[1].state, FindingState::Unverified);
        assert!(out[0].reason.contains(why), "{}", out[0].reason);
    }
    assert_clean(&repo);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn a_missing_test_or_edited_production_code_is_never_run() {
    let repo = repo();
    let cases = [
        Behaviour::Write(Vec::new()),
        Behaviour::Write(vec![("src.txt", "ok\n")]),
        Behaviour::Write(vec![
            ("tests/f_test.sh", "true\n"),
            ("lib.rs", "fn x() {}\n"),
        ]),
    ];
    for behaviour in cases {
        let (agents, _) = source(Some(behaviour));
        let out = verify(&env(&repo, SH, 3, 30), &agents, vec![candidate("a", false)]).await;
        assert_eq!(out[0].state, FindingState::Unverified);
        assert!(
            out[0].attempted && out[0].error.is_none(),
            "{}",
            out[0].reason
        );
    }
    assert_clean(&repo);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn the_budget_bounds_the_findings_tried_and_the_rest_are_listed() {
    let repo = repo();
    let (agents, calls) = source(Some(writes("grep -q ok src.txt\n")));
    let all = vec![
        candidate("a", false),
        candidate("b", true),
        candidate("c", false),
    ];
    let out = verify(&env(&repo, SH, 1, 30), &agents, all).await;
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "only the highest ranked is tried"
    );
    assert_eq!(
        out.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["a", "b", "c"]
    );
    assert_eq!(out[0].state, FindingState::Verified);
    assert!(!out[1].attempted && out[1].reason.contains("at most 1"));
    assert_eq!(out[1].state, FindingState::Grounded);
    assert_eq!(out[2].state, FindingState::Unverified);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn no_test_command_and_no_agent_are_typed_errors() {
    let repo = repo();
    let (agents, calls) = source(Some(writes("true\n")));
    let out = verify(&env(&repo, &[], 3, 30), &agents, vec![candidate("a", true)]).await;
    assert_eq!(
        out[0].error.as_ref().map(|e| e.code),
        Some(VerifyErrorCode::NoTestCommand)
    );
    assert_eq!(
        out[0].state,
        FindingState::Grounded,
        "the grounded check still holds"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    let (none, _) = source(None);
    let out = verify(&env(&repo, SH, 3, 30), &none, vec![candidate("a", false)]).await;
    assert_eq!(
        out[0].error.as_ref().map(|e| e.code),
        Some(VerifyErrorCode::AgentUnavailable)
    );
    assert_clean(&repo);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn a_command_that_cannot_start_is_an_infrastructure_error() {
    let repo = repo();
    let (agents, calls) = source(Some(writes("true\n")));
    let out = verify(
        &env(&repo, &["/no/such/test-runner"], 3, 30),
        &agents,
        vec![candidate("a", false)],
    )
    .await;
    assert_eq!(
        out[0].error.as_ref().map(|e| e.code),
        Some(VerifyErrorCode::TestInfraError)
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0, "no point asking the agent");
    assert_clean(&repo);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn a_suite_that_already_fails_on_the_branch_cannot_confirm_a_finding() {
    let repo = repo();
    let (agents, calls) = source(Some(writes("grep -q ok src.txt\n")));
    let out = verify(
        &env(&repo, &["sh", "-c", "exit 1"], 3, 30),
        &agents,
        vec![candidate("a", false)],
    )
    .await;
    assert_eq!(out[0].state, FindingState::Unverified);
    assert!(out[0].reason.contains("already fails"), "{}", out[0].reason);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_clean(&repo);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn a_hung_agent_and_a_hung_test_time_out_and_leave_nothing_behind() {
    let repo = repo();
    let (hung, _) = source(Some(Behaviour::Hang));
    let out = verify(&env(&repo, SH, 3, 1), &hung, vec![candidate("a", false)]).await;
    assert_eq!(
        out[0].error.as_ref().map(|e| e.code),
        Some(VerifyErrorCode::Timeout),
        "{}",
        out[0].reason
    );
    assert_clean(&repo);

    let (agents, _) = source(Some(writes("true\n")));
    let slow = ["sh", "-c", "sleep 30", "x", "{tests}"];
    let out = verify(
        &env(&repo, &slow, 3, 1),
        &agents,
        vec![candidate("a", true)],
    )
    .await;
    assert_eq!(
        out[0].error.as_ref().map(|e| e.code),
        Some(VerifyErrorCode::Timeout),
        "{}",
        out[0].reason
    );
    assert_eq!(out[0].state, FindingState::Grounded);
    assert_clean(&repo);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[tokio::test]
async fn a_targeted_command_receives_only_the_agent_files() {
    let repo = repo();
    let (agents, _) = source(Some(writes("grep -q ok src.txt\n")));
    let targeted = [
        "sh",
        "-c",
        "for f in \"$@\"; do sh \"$f\" || exit 1; done",
        "x",
        "{tests}",
    ];
    let out = verify(
        &env(&repo, &targeted, 3, 30),
        &agents,
        vec![candidate("a", false)],
    )
    .await;
    assert_eq!(out[0].state, FindingState::Verified, "{}", out[0].reason);
    fs::remove_dir_all(repo).expect("cleanup");
}
