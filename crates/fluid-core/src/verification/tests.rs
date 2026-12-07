use super::*;
use crate::plugins::result_shapes::FindingState;

const FIXTURE: &str = include_str!("../../../../fixtures/contracts/verify.json");

fn fixture() -> serde_json::Value {
    serde_json::from_str(FIXTURE).expect("fixture json")
}

fn request() -> VerifyRequest {
    serde_json::from_value(fixture()["request"].clone()).expect("request")
}

#[test]
fn shared_fixture_round_trips_through_the_rust_contract() {
    let value = fixture();
    let request: VerifyRequest = serde_json::from_value(value["request"].clone()).expect("request");
    assert_eq!(
        serde_json::to_value(&request).expect("ser"),
        value["request"]
    );
    let response: VerifyResponse =
        serde_json::from_value(value["response"].clone()).expect("response");
    assert_eq!(response.results[0].state, FindingState::Verified);
    assert_eq!(
        serde_json::to_value(&response).expect("ser"),
        value["response"]
    );
    let errored: FindingVerification =
        serde_json::from_value(value["errored"].clone()).expect("errored");
    assert_eq!(
        errored.error.as_ref().map(|e| e.code),
        Some(VerifyErrorCode::Timeout)
    );
    assert_eq!(
        serde_json::to_value(&errored).expect("ser"),
        value["errored"]
    );
}

#[test]
fn a_request_cannot_carry_a_command_a_path_or_a_budget() {
    for key in ["testCommand", "command", "path", "maxFindings", "budget"] {
        let mut body = fixture()["request"].clone();
        body[key] = serde_json::json!(["rm", "-rf", "/"]);
        assert!(
            serde_json::from_value::<VerifyRequest>(body).is_err(),
            "`{key}` must be refused"
        );
    }
}

#[test]
fn error_codes_are_snake_case() {
    let codes = [
        VerifyErrorCode::Timeout,
        VerifyErrorCode::AgentUnavailable,
        VerifyErrorCode::NoTestCommand,
        VerifyErrorCode::TestInfraError,
    ];
    let text: Vec<String> = codes
        .iter()
        .map(|code| serde_json::to_string(code).expect("ser"))
        .collect();
    assert_eq!(
        text,
        [
            "\"timeout\"",
            "\"agent_unavailable\"",
            "\"no_test_command\"",
            "\"test_infra_error\""
        ]
    );
}

#[test]
fn the_budget_has_documented_defaults_and_is_clamped() {
    let budget = VerificationSettings::default().budget();
    assert_eq!(
        (
            budget.max_findings,
            budget.finding_timeout_secs,
            budget.total_timeout_secs
        ),
        (
            DEFAULT_MAX_FINDINGS,
            DEFAULT_FINDING_TIMEOUT_SECS,
            DEFAULT_TOTAL_TIMEOUT_SECS
        )
    );
    let wild = VerificationSettings {
        max_findings: Some(0),
        finding_timeout_secs: Some(u32::MAX),
        total_timeout_secs: Some(u32::MAX),
        ..VerificationSettings::default()
    }
    .budget();
    assert_eq!(wild.max_findings, 1);
    assert_eq!(wild.finding_timeout_secs, MAX_FINDING_TIMEOUT_SECS);
    assert_eq!(wild.total_timeout_secs, MAX_TOTAL_TIMEOUT_SECS);
}

#[test]
fn selection_keeps_the_answer_order_and_refuses_bad_ids() {
    let mut request = request();
    request.finding_ids = Some(vec!["f-9a02".into()]);
    assert_eq!(select_findings(&request), Ok(vec![1]));
    request.finding_ids = None;
    assert_eq!(select_findings(&request), Ok(vec![0, 1]));
    request.finding_ids = Some(vec!["nope".into()]);
    assert_eq!(
        select_findings(&request),
        Err(VerifyRequestError::UnknownFindingId("nope".into()))
    );
    request.finding_ids = Some(Vec::new());
    assert_eq!(
        select_findings(&request),
        Err(VerifyRequestError::NothingToVerify)
    );
    request.finding_ids = None;
    let twin = request.answer.findings[0].clone();
    request.answer.findings.push(twin);
    assert!(matches!(
        select_findings(&request),
        Err(VerifyRequestError::DuplicateFindingId(_))
    ));
}

fn resolved() -> Anchor {
    Anchor::Resolved("anchor ok".into())
}

fn unresolved() -> Anchor {
    Anchor::Unresolved("anchor not found".into())
}

fn ran(branch: TestRun, base: Option<TestRun>) -> Evidence {
    Evidence::Ran {
        branch,
        base,
        tests: vec!["tests/f_test.sh".into()],
        tail: "assertion failed\nleft: 1\x1b[31m".into(),
    }
}

#[test]
fn verified_needs_a_test_that_fails_on_the_branch_and_passes_on_the_base() {
    for anchor in [resolved(), unresolved()] {
        let done = conclude("f", &anchor, ran(TestRun::Failed, Some(TestRun::Passed)));
        assert_eq!(done.state, FindingState::Verified);
        assert!(done.attempted && done.error.is_none());
    }
}

#[test]
fn a_test_that_does_not_separate_branch_from_base_is_not_evidence() {
    let cases = [
        ran(TestRun::Passed, None),
        ran(TestRun::Failed, Some(TestRun::Failed)),
        Evidence::NoTest("the agent wrote no test".into()),
        Evidence::NotAttempted("budget".into()),
    ];
    for evidence in cases {
        assert_eq!(
            conclude("f", &resolved(), evidence.clone()).state,
            FindingState::Grounded,
            "{evidence:?}"
        );
        assert_eq!(
            conclude("f", &unresolved(), evidence).state,
            FindingState::Unverified
        );
    }
}

#[test]
fn timeouts_and_infrastructure_failures_are_typed_never_silent() {
    let timeout = conclude("f", &unresolved(), ran(TestRun::Timeout, None));
    assert_eq!(
        timeout.error.map(|e| e.code),
        Some(VerifyErrorCode::Timeout)
    );
    let base = conclude(
        "f",
        &unresolved(),
        ran(TestRun::Failed, Some(TestRun::Timeout)),
    );
    assert_eq!(base.error.map(|e| e.code), Some(VerifyErrorCode::Timeout));
    let infra = conclude(
        "f",
        &resolved(),
        ran(TestRun::Infra("no such file".into()), None),
    );
    assert_eq!(infra.state, FindingState::Grounded);
    assert_eq!(
        infra.error.map(|e| e.code),
        Some(VerifyErrorCode::TestInfraError)
    );
    let aborted = conclude(
        "f",
        &unresolved(),
        Evidence::Aborted(VerifyError::new(VerifyErrorCode::NoTestCommand, "none")),
    );
    assert_eq!(
        aborted.error.map(|e| e.code),
        Some(VerifyErrorCode::NoTestCommand)
    );
    assert!(aborted.attempted);
    assert!(!conclude("f", &resolved(), Evidence::NotAttempted("b".into())).attempted);
}

#[test]
fn a_verified_reason_names_the_test_and_a_sanitised_output_tail() {
    let done = conclude(
        "f",
        &unresolved(),
        ran(TestRun::Failed, Some(TestRun::Passed)),
    );
    assert!(done.reason.contains("tests/f_test.sh"), "{}", done.reason);
    assert!(
        done.reason.contains("assertion failed | left: 1"),
        "{}",
        done.reason
    );
    assert!(!done.reason.contains('\x1b') && !done.reason.contains('\n'));
}

#[test]
fn a_build_error_is_not_evidence_and_the_tail_is_clipped_from_the_front() {
    assert_eq!(
        looks_broken("error[E0425]: cannot find value"),
        Some("error[E")
    );
    assert_eq!(looks_broken("assertion `left == right` failed"), None);
    let broken = conclude(
        "f",
        &resolved(),
        ran(TestRun::Broken("SyntaxError".into()), None),
    );
    assert_eq!(broken.state, FindingState::Grounded);
    assert!(broken.reason.contains("does not build or load") && broken.error.is_none());
    let long = "x".repeat(1000);
    let clipped = sanitize_tail(&format!("first\n{long}end"), 50);
    assert!(
        clipped.starts_with("...") && clipped.ends_with("end") && clipped.chars().count() <= 53
    );
}
