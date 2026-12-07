//! The service against a real git repository, a fake agent that writes files and a fake test command
//! (`sh`): no real agent, no real test framework.

use std::{
    fs,
    path::{Path, PathBuf},
    pin::Pin,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use fluid_core::{
    AgentPort, AgentRequest, AgentResponse, Anchor, PluginError, PluginManifest, VerifyBudget,
    VerifyErrorCode,
    plugins::result_shapes::{Finding, FindingState},
};

use super::{AgentSource, Candidate, VerifyEnv, verify};

/// Runs every `tests/*_test.sh`; with no file it passes.
const SUITE: &str =
    "for f in tests/*_test.sh; do [ -e \"$f\" ] || continue; sh \"$f\" || exit 1; done";

#[derive(Clone)]
enum Behaviour {
    Write(Vec<(&'static str, &'static str)>),
    Hang,
}

struct FakeAgent {
    worktree: PathBuf,
    behaviour: Behaviour,
    calls: Arc<AtomicUsize>,
}

impl AgentPort for FakeAgent {
    fn manifest(&self) -> PluginManifest {
        crate::agents::FakeAgent.manifest()
    }

    fn run<'a>(
        &'a self,
        _request: &'a AgentRequest,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>>
    {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match &self.behaviour {
                Behaviour::Hang => std::future::pending().await,
                Behaviour::Write(files) => {
                    for (path, text) in files {
                        let target = self.worktree.join(path);
                        fs::create_dir_all(target.parent().expect("parent")).expect("dir");
                        fs::write(target, text).expect("write");
                    }
                }
            }
            Ok(AgentResponse {
                agent: "fake".into(),
                session: "s".into(),
                patches: Vec::new(),
                messages: Vec::new(),
                narrative: None,
            })
        })
    }
}

struct Source {
    behaviour: Option<Behaviour>,
    calls: Arc<AtomicUsize>,
}

impl AgentSource for Source {
    fn agent_in<'a>(
        &'a self,
        worktree: &'a Path,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<Arc<dyn AgentPort>, String>> + Send + 'a>>
    {
        Box::pin(async move {
            let behaviour = self.behaviour.clone().ok_or("no default agent")?;
            Ok(Arc::new(FakeAgent {
                worktree: worktree.to_path_buf(),
                behaviour,
                calls: self.calls.clone(),
            }) as Arc<dyn AgentPort>)
        })
    }
}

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

/// `main` has `src.txt = ok`; `feature` has `src.txt = bug`.
fn repo() -> PathBuf {
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "fluid-verify-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).expect("dir");
    git(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("src.txt"), "ok\n").expect("src");
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    git(&dir, &["checkout", "-q", "-b", "feature"]);
    fs::write(dir.join("src.txt"), "bug\n").expect("src");
    git(&dir, &["commit", "-qam", "change"]);
    git(&dir, &["checkout", "-q", "main"]);
    dir
}

fn env(repo: &Path, command: &[&str], max: u32, secs: u32) -> VerifyEnv {
    VerifyEnv {
        repo_dir: repo.to_path_buf(),
        scratch_dir: repo.to_path_buf(),
        branch_rev: "feature".into(),
        base_rev: "main".into(),
        test_command: command.iter().map(ToString::to_string).collect(),
        budget: VerifyBudget {
            max_findings: max,
            finding_timeout_secs: secs,
            total_timeout_secs: secs * 4,
        },
    }
}

fn candidate(id: &str, grounded: bool) -> Candidate {
    let finding: Finding = serde_json::from_value(serde_json::json!({
        "id": id, "path": "src.txt", "side": "new", "line": 1, "kind": "chip", "label": "bug",
        "confidence": "likely", "approximate": false, "source": "agent", "rule": "agent.correctness",
        "ruleSummary": "s", "state": "verified", "repeatKey": id,
    }))
    .expect("finding");
    let anchor = if grounded {
        Anchor::Resolved("anchor ok".into())
    } else {
        Anchor::Unresolved("anchor not found".into())
    };
    Candidate { finding, anchor }
}

fn source(behaviour: Option<Behaviour>) -> (Source, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    (
        Source {
            behaviour,
            calls: calls.clone(),
        },
        calls,
    )
}

fn writes(text: &'static str) -> Behaviour {
    Behaviour::Write(vec![("tests/f_test.sh", text)])
}

fn assert_clean(repo: &Path) {
    let listed = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["worktree", "list"])
        .output()
        .expect("list");
    assert_eq!(
        String::from_utf8_lossy(&listed.stdout).lines().count(),
        1,
        "worktrees left behind"
    );
    assert!(!repo.join(".fluid-coding/verify/run-0").exists());
    let left = fs::read_dir(repo.join(".fluid-coding/verify"))
        .map(|mut d| d.next().is_some())
        .unwrap_or(false);
    assert!(!left, "scratch directory left behind");
}

const SH: &[&str] = &["sh", "-c", SUITE];

#[tokio::test]
async fn a_test_that_fails_on_the_branch_and_passes_on_the_base_verifies_even_without_an_anchor() {
    let repo = repo();
    let (agents, calls) = source(Some(writes("grep -q ok src.txt\n")));
    let out = verify(&env(&repo, SH, 3, 30), &agents, vec![candidate("a", false)]).await;
    assert_eq!(out[0].state, FindingState::Verified, "{}", out[0].reason);
    assert!(out[0].attempted && out[0].error.is_none());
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
