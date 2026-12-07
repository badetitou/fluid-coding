//! Finding verification (#296, ADR-0066). For the highest-ranked findings, within a bounded budget, the
//! agent writes a test for the finding through the Agent port (inside a scratch worktree, never the
//! user's checkout), the project's test command runs on the branch and on the base in scratch
//! worktrees, and `fluid_core::conclude` maps the outcome to a state. The grounded check (Model) needs
//! no agent and covers every finding. Nothing here writes the ledger.

mod attempt;
mod test_run;
mod written;

use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::Arc,
    time::{Duration, Instant},
};

use fluid_core::{
    AgentPort, Anchor, Evidence, FindingVerification, TEST_FILES_TOKEN, TestRun, VerifyBudget,
    VerifyErrorCode, conclude, plugins::result_shapes::Finding,
};
use fluid_index::{ScratchWorktree, scratch_root, sweep_scratch};

use attempt::{aborted, add_worktree, attempt};
use test_run::run_tests;

pub(crate) type AgentFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Arc<dyn AgentPort>, String>> + Send + 'a>>;

/// Resolves the agent for one test-writing turn, running in `worktree` with edit access only there.
pub(crate) trait AgentSource: Send + Sync {
    fn agent_in<'a>(&'a self, worktree: &'a Path) -> AgentFuture<'a>;
}

/// What a run works on. `test_command` comes from the project config, nowhere else.
pub(crate) struct VerifyEnv {
    /// A checkout of the repository, used only to add and remove scratch worktrees.
    pub(crate) repo_dir: PathBuf,
    /// The project's checkout whose `.fluid-coding/verify/` holds the scratch worktrees.
    pub(crate) scratch_dir: PathBuf,
    pub(crate) branch_rev: String,
    pub(crate) base_rev: String,
    pub(crate) test_command: Vec<String>,
    pub(crate) budget: VerifyBudget,
}

/// A finding with its grounded check, in the order to try them.
pub(crate) struct Candidate {
    pub(crate) finding: Finding,
    pub(crate) anchor: Anchor,
}

pub(super) struct Ctx<'a> {
    pub(super) env: &'a VerifyEnv,
    pub(super) agents: &'a dyn AgentSource,
    pub(super) run_id: String,
    pub(super) root: PathBuf,
    /// The command has `{tests}`: it runs only the agent's files.
    pub(super) targeted: bool,
}

/// Removes the run's scratch directory last, whatever ended the run (it is declared before any worktree).
struct RootGuard(PathBuf);

impl Drop for RootGuard {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            if self.0.exists() {
                tracing::warn!(%error, "verify: scratch directory left behind");
            }
        }
    }
}

fn finish(candidate: &Candidate, evidence: Evidence) -> FindingVerification {
    conclude(
        &candidate.finding.annotation.id,
        &candidate.anchor,
        evidence,
    )
}

fn all(candidates: &[Candidate], evidence: &Evidence) -> Vec<FindingVerification> {
    candidates
        .iter()
        .map(|candidate| finish(candidate, evidence.clone()))
        .collect()
}

/// Verifies `candidates` (already in rank order). One entry per candidate, in order.
pub(crate) async fn verify(
    env: &VerifyEnv,
    agents: &dyn AgentSource,
    candidates: Vec<Candidate>,
) -> Vec<FindingVerification> {
    let started = Instant::now();
    let total = Duration::from_secs(u64::from(env.budget.total_timeout_secs));
    let per_finding = Duration::from_secs(u64::from(env.budget.finding_timeout_secs));
    let limit = env.budget.max_findings as usize;
    let tried = candidates.len().min(limit);
    let not_attempted = Evidence::NotAttempted(format!(
        "not attempted: a run tests at most {limit} findings, highest ranked first"
    ));
    let mut results: Vec<FindingVerification> = candidates[tried..]
        .iter()
        .map(|candidate| finish(candidate, not_attempted.clone()))
        .collect();
    let first = &candidates[..tried];
    if env.test_command.iter().all(|part| part.trim().is_empty()) {
        let none = aborted(
            VerifyErrorCode::NoTestCommand,
            "the project config has no `settings.verification.testCommand`",
        );
        let mut head = all(first, &none);
        head.append(&mut results);
        return head;
    }
    sweep_scratch(&env.scratch_dir);
    let ctx = Ctx {
        env,
        agents,
        run_id: format!("{}-{}", std::process::id(), crate::time::now_unix()),
        root: scratch_root(&env.scratch_dir).join(format!("run-{}", std::process::id())),
        targeted: env.test_command.iter().any(|part| part == TEST_FILES_TOKEN),
    };
    let _cleanup = RootGuard(ctx.root.clone());
    let mut head = Vec::with_capacity(tried);
    if !ctx.targeted {
        if let Some(evidence) = broken_baseline(&ctx, per_finding.min(total)).await {
            let mut head = all(first, &evidence);
            head.append(&mut results);
            return head;
        }
    }
    for (n, candidate) in first.iter().enumerate() {
        let spent = started.elapsed();
        let evidence = if spent >= total {
            aborted(
                VerifyErrorCode::Timeout,
                "the run's total timeout was reached before this finding",
            )
        } else {
            let deadline = Instant::now() + per_finding.min(total - spent);
            attempt(&ctx, &candidate.finding, n, deadline).await
        };
        head.push(finish(candidate, evidence));
    }
    head.append(&mut results);
    head
}

/// Without `{tests}` the whole suite runs, so a suite that already fails on the branch proves nothing:
/// it is run once, clean, before any finding. `Some(evidence)` means no finding can be verified.
async fn broken_baseline(ctx: &Ctx<'_>, limit: Duration) -> Option<Evidence> {
    let env = ctx.env;
    let worktree: ScratchWorktree =
        match add_worktree(&env.repo_dir, ctx.root.join("baseline"), &env.branch_rev).await {
            Ok(worktree) => worktree,
            Err(evidence) => return Some(evidence),
        };
    let (run, tail) = run_tests(&env.test_command, worktree.path(), &[], limit).await;
    match run {
        TestRun::Passed => None,
        TestRun::Failed => Some(Evidence::NotAttempted(format!(
            "the test command already fails on the branch before any finding test, so it cannot confirm a finding{}",
            if tail.is_empty() {
                String::new()
            } else {
                format!(" ({})", last_line(&tail))
            }
        ))),
        TestRun::Timeout => Some(aborted(
            VerifyErrorCode::Timeout,
            "the clean run of the test command on the branch timed out",
        )),
        TestRun::Infra(why) => Some(aborted(
            VerifyErrorCode::TestInfraError,
            format!("the test command could not run on the branch: {why}"),
        )),
    }
}

fn last_line(text: &str) -> String {
    text.lines()
        .last()
        .unwrap_or("")
        .chars()
        .take(160)
        .collect()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
