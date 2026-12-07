//! One finding's attempt: two scratch worktrees (branch and base), one agent turn that writes a test in
//! the branch worktree, the test command on the branch and, only if it failed there, on the base. Every
//! phase is bounded by the finding's deadline; every failure is a typed `Evidence::Aborted`.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use fluid_core::{
    AgentRequest, Evidence, TestRun, TrustMode, VerifyError, VerifyErrorCode,
    plugins::result_shapes::Finding,
};
use fluid_index::{ScratchWorktree, changed_files};

use super::{
    Ctx,
    test_run::run_tests,
    written::{check_written, copy_to_base, prompt},
};

pub(super) fn aborted(code: VerifyErrorCode, message: impl Into<String>) -> Evidence {
    Evidence::Aborted(VerifyError::new(code, message))
}

fn timed_out(phase: &str) -> Evidence {
    aborted(
        VerifyErrorCode::Timeout,
        format!("timed out during {phase}"),
    )
}

fn left(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now())
}

/// Adds a scratch worktree off the async threads.
pub(super) async fn add_worktree(
    repo: &Path,
    path: PathBuf,
    rev: &str,
) -> Result<ScratchWorktree, Evidence> {
    let (repo, rev) = (repo.to_path_buf(), rev.to_string());
    tokio::task::spawn_blocking(move || ScratchWorktree::add(&repo, &path, &rev))
        .await
        .map_err(|error| {
            aborted(
                VerifyErrorCode::TestInfraError,
                format!("worktree task stopped: {error}"),
            )
        })?
        .map_err(|error| {
            aborted(
                VerifyErrorCode::TestInfraError,
                format!("worktree could not be created: {error}"),
            )
        })
}

/// Stops the agent's run when the attempt ends early, so no agent process outlives it.
struct StopRun(String);

impl Drop for StopRun {
    fn drop(&mut self) {
        crate::agents::stop_run(&self.0);
    }
}

pub(super) async fn attempt(
    ctx: &Ctx<'_>,
    finding: &Finding,
    n: usize,
    deadline: Instant,
) -> Evidence {
    let env = ctx.env;
    let root = ctx.root.join(format!("{n}"));
    let branch = match add_worktree(&env.repo_dir, root.join("branch"), &env.branch_rev).await {
        Ok(worktree) => worktree,
        Err(evidence) => return evidence,
    };
    let base = match add_worktree(&env.repo_dir, root.join("base"), &env.base_rev).await {
        Ok(worktree) => worktree,
        Err(evidence) => return evidence,
    };
    let agent = match ctx.agents.agent_in(branch.path()).await {
        Ok(agent) => agent,
        Err(why) => return aborted(VerifyErrorCode::AgentUnavailable, why),
    };
    let conversation = format!("verify-{}-{n}", ctx.run_id);
    let request = AgentRequest {
        conversation_id: Some(conversation.clone()),
        task_key: format!("verify:{}", finding.annotation.id),
        prompt: prompt(finding, ctx.targeted),
        trust: TrustMode::Ask,
        files: vec![finding.annotation.path.clone()],
        brief: None,
        model: None,
        attachments: Vec::new(),
    };
    let _stop = StopRun(conversation);
    match tokio::time::timeout(left(deadline), agent.run(&request)).await {
        Err(_) => return timed_out("the agent turn"),
        Ok(Err(error)) => return aborted(VerifyErrorCode::AgentUnavailable, error.to_string()),
        Ok(Ok(_)) => {}
    }
    let dir = branch.path().to_path_buf();
    let changed = match tokio::task::spawn_blocking(move || changed_files(&dir)).await {
        Ok(Ok(changed)) => changed,
        Ok(Err(error)) => {
            return aborted(
                VerifyErrorCode::TestInfraError,
                format!("the branch worktree could not be read: {error}"),
            );
        }
        Err(error) => {
            return aborted(
                VerifyErrorCode::TestInfraError,
                format!("status task stopped: {error}"),
            );
        }
    };
    let files = match check_written(&changed, branch.path()) {
        Ok(files) => files,
        Err(reason) => return Evidence::NoTest(reason),
    };
    if let Err(reason) = copy_to_base(&files, branch.path(), base.path()) {
        return Evidence::NoTest(reason);
    }
    let (branch_run, _) = run_tests(&env.test_command, branch.path(), &files, left(deadline)).await;
    if branch_run != TestRun::Failed {
        return Evidence::Ran {
            branch: branch_run,
            base: None,
        };
    }
    let (base_run, _) = run_tests(&env.test_command, base.path(), &files, left(deadline)).await;
    Evidence::Ran {
        branch: branch_run,
        base: Some(base_run),
    }
}
