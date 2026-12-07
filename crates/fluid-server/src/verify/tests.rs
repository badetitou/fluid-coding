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
    fs::write(dir.join(".gitignore"), "tests/*_ignored.sh\n").expect("ignore");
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

mod cases;
mod guards;
