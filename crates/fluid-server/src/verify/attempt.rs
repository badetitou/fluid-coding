//! One finding's attempt: two scratch worktrees (branch and base), one agent turn that writes a test in
//! the branch worktree, the test command on the branch and, only if it failed there, on the base. Every
//! phase is bounded by the finding's deadline; every failure is a typed `Evidence::Aborted`.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use fluid_core::{
    AgentRequest, Evidence, TestRun, TrustMode, VerifyError, VerifyErrorCode, looks_broken,
    plugins::result_shapes::Finding,
};
use fluid_index::ScratchWorktree;

use super::{
    Ctx,
    test_run::run_tests,
    written::{check_written, copy_to_base, one_line, prompt},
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

/// A directory name that does not say what it holds (`1-9f3c...`), random per process and call.
fn opaque(n: usize) -> String {
    use std::hash::{BuildHasher, Hasher};
    static STATE: std::sync::LazyLock<std::collections::hash_map::RandomState> =
        std::sync::LazyLock::new(std::collections::hash_map::RandomState::new);
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut hasher = STATE.build_hasher();
    hasher.write_u64(CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    format!("{n}-{:016x}", hasher.finish())
}

/// Stops the agent's run when the attempt ends early, so no agent process outlives it. The AI review
/// (#319) uses it too: the same guard, the same stop, the same "no process outlives the request".
pub(crate) struct StopRun(pub(crate) String);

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
    // Opaque directory names: nothing the agent can read tells it where the other tree will be.
    let root = ctx.root.join(opaque(n));
    let branch = match add_worktree(&env.repo_dir, root.join(opaque(n)), &env.branch_rev).await {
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
        files: vec![one_line(&finding.annotation.path, 200)],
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
    // The agent's turn is over and awaited; stop its process before anything reads what it left.
    drop(_stop);
    let reader = branch.reader();
    let looked = tokio::task::spawn_blocking(move || {
        let changed = reader.changed_files()?;
        let files = check_written(&changed, reader.path());
        let audit = match &files {
            Ok(files) => reader.audit(files)?,
            Err(_) => None,
        };
        Ok::<_, fluid_core::GitError>((files, audit))
    })
    .await;
    let (files, audit) = match looked {
        Ok(Ok(found)) => found,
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
    let files = match files {
        Ok(files) => files,
        Err(reason) => return Evidence::NoTest(reason),
    };
    if let Some(reason) = audit {
        return Evidence::NoTest(reason);
    }
    // The base worktree exists only now: the agent's turn is over, so nothing it could write (its editor
    // tools are not path-checked) can reach a base that was not there yet.
    let base = match add_worktree(&env.repo_dir, root.join(opaque(n)), &env.base_rev).await {
        Ok(worktree) => worktree,
        Err(evidence) => return evidence,
    };
    if let Err(reason) = copy_to_base(&files, branch.path(), base.path()) {
        return Evidence::NoTest(reason);
    }
    let on_branch = || run_branch(&env.test_command, branch.path(), &files, deadline);
    let (first, tail) = on_branch().await;
    let ran = |branch, base, tail| Evidence::Ran {
        branch,
        base,
        tests: files.clone(),
        tail,
    };
    if first != TestRun::Failed {
        return ran(first, None, tail);
    }
    // A failure must repeat: one flaky or environmental failure is not evidence.
    let (second, tail) = on_branch().await;
    match second {
        TestRun::Passed => {
            return Evidence::NoTest(
                "the test failed once and passed on re-run on the branch: flaky, not evidence"
                    .into(),
            );
        }
        TestRun::Failed => {}
        other => return ran(other, None, tail),
    }
    let (base_run, _) = run_tests(&env.test_command, base.path(), &files, left(deadline)).await;
    ran(TestRun::Failed, Some(base_run), tail)
}

/// One test run on the branch; a failure whose output is a build, import or syntax error is `Broken`.
async fn run_branch(
    command: &[String],
    dir: &Path,
    files: &[String],
    deadline: Instant,
) -> (TestRun, String) {
    let (run, tail) = run_tests(command, dir, files, left(deadline)).await;
    match (&run, looks_broken(&tail)) {
        (TestRun::Failed, Some(pattern)) => (TestRun::Broken(pattern.into()), tail),
        _ => (run, tail),
    }
}
