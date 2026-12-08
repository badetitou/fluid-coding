//! `POST /api/review/verify` (#296, ADR-0066): the state of findings, by evidence. Every finding gets the
//! grounded check against the Model (no agent); the highest-ranked ones, within the project's budget, also
//! get a test written by the agent in a scratch worktree and run on the branch and on the base. The test
//! command, the agent and the budget come from the project config (`settings.verification`), never from
//! the body (unknown fields are refused). The ledger is not read or written here.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, LazyLock, Mutex as StdMutex},
};

use axum::{Json, extract::State};
use fluid_core::{
    AgentPort, Anchor, VerifyRequest, VerifyResponse, plugins::result_shapes::Finding, scope_of,
    select_findings,
};
use tokio::sync::Mutex;

use crate::{
    AppState,
    agents::{self, RunContext, Workdir},
    error::ApiError,
    model_service::{Snapshot, project_root},
    projects::configured_project,
    verify::{AgentSource, Candidate, VerifyEnv, verify},
};

/// One verification at a time per project: scratch worktrees and agent turns are heavy, and the
/// stale-scratch sweep at the start of a run is only safe when nothing else runs on that project.
fn running(root: &Path) -> Arc<Mutex<()>> {
    static LOCKS: LazyLock<StdMutex<HashMap<PathBuf, Arc<Mutex<()>>>>> =
        LazyLock::new(StdMutex::default);
    let mut locks = LOCKS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    locks.entry(root.to_path_buf()).or_default().clone()
}

/// Resolves the agent the project names (else the General default) with its cwd in the scratch worktree.
struct RouteAgents {
    state: AppState,
    agent: Option<String>,
}

impl AgentSource for RouteAgents {
    fn agent_in<'a>(
        &'a self,
        worktree: &'a Path,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<Arc<dyn AgentPort>, String>> + Send + 'a>>
    {
        Box::pin(async move {
            let context = RunContext {
                must_be_gated: false,
                cwd: Some(Workdir::TaskWorktree(worktree.to_path_buf())),
                tools: Vec::new(),
                telemetry_key: "verify",
                model: None,
            };
            agents::for_run(&self.state, self.agent.as_deref(), context)
                .await
                .map_err(|error| error.to_string())
        })
    }
}

/// The grounded check of each finding, in one blocking pass over the Model; the reason when the Model
/// cannot answer is on every finding instead of an empty answer.
async fn anchors(state: &AppState, findings: &[Finding]) -> Vec<Anchor> {
    let unavailable = |why: String| vec![Anchor::Unresolved(why); findings.len()];
    let index = match state.inner.model.snapshot().await {
        Snapshot::Ready { index, .. } => index,
        Snapshot::Indexing { .. } => {
            return unavailable(
                "the Model is still indexing, so the anchor was not checked".into(),
            );
        }
        Snapshot::Failed(status) => {
            let why = status.error.unwrap_or_default();
            return unavailable(format!(
                "the Model failed ({why}), so the anchor was not checked"
            ));
        }
    };
    let list = findings.to_vec();
    let checked = tokio::task::spawn_blocking(move || {
        let index = index.lock().ok()?;
        Some(
            list.iter()
                .map(|f| {
                    let a = &f.annotation;
                    fluid_index::resolve_anchor(index.model(), &a.path, a.side, a.line)
                })
                .collect::<Vec<_>>(),
        )
    })
    .await
    .ok()
    .flatten();
    checked.unwrap_or_else(|| {
        tracing::error!("verify: the anchor check stopped");
        unavailable("the anchor check stopped before it finished".into())
    })
}

/// Where the branch and the base are read: the review target when there is one, else the project.
async fn revisions(state: &AppState, project_dir: &Path) -> (std::path::PathBuf, String, String) {
    let target = state.inner.review.read().await.clone();
    let (dir, base) = match target {
        Some(target) => (target.path, target.base),
        None => (
            project_dir.to_path_buf(),
            state.workspace().await.base.clone(),
        ),
    };
    let resolved = tokio::task::spawn_blocking({
        let (dir, base) = (dir.clone(), base.clone());
        move || {
            let pin = |rev: &str| {
                fluid_index::resolve_commit(&dir, rev).unwrap_or_else(|error| {
                    // Unpinned, the revision is resolved again per finding; a bad one fails each attempt
                    // with a typed `test_infra_error` instead of testing something else.
                    tracing::warn!(%error, rev, dir = %dir.display(), "verify: revision not pinned");
                    rev.to_string()
                })
            };
            (pin("HEAD"), pin(&base))
        }
    })
    .await
    .unwrap_or_else(|error| {
        tracing::warn!(%error, "verify: revision task stopped, using HEAD and the review base unpinned");
        ("HEAD".into(), base.clone())
    });
    (dir, resolved.0, resolved.1)
}

/// Verifications running at once across projects: each holds scratch worktrees and an agent turn.
pub(crate) const MAX_CONCURRENT: usize = 2;

fn busy() -> ApiError {
    ApiError::conflict("a verification is already running").with_code("verification_busy")
}

pub(crate) async fn post(
    State(state): State<AppState>,
    surface: Option<axum::Extension<crate::Surface>>,
    Json(request): Json<VerifyRequest>,
) -> Result<Json<VerifyResponse>, ApiError> {
    // Verification runs the project's test command and an agent: this computer only. No surface marker
    // is treated as the network (fail closed).
    let surface = surface.map_or(crate::Surface::Lan, |axum::Extension(surface)| surface);
    if surface == crate::Surface::Lan {
        return Err(ApiError::forbidden(
            "finding verification can only be started from this computer",
        )
        .with_code("loopback_only"));
    }
    respond(&state, request, None, &state.inner.verify_gate)
        .await
        .map(Json)
}

/// The route's work. `agents` is `None` in production (the agent the project config names); tests pass a
/// double that writes files.
pub(crate) async fn respond(
    state: &AppState,
    request: VerifyRequest,
    agents: Option<&dyn AgentSource>,
    gate: &tokio::sync::Semaphore,
) -> Result<VerifyResponse, ApiError> {
    let selected = select_findings(&request).map_err(|error| {
        ApiError::unprocessable(error.to_string()).with_code("invalid_verify_request")
    })?;
    let project = configured_project(state).await?;
    let settings = project.settings.verification.clone().unwrap_or_default();
    let budget = settings.budget();
    let scratch_dir = project_root(&project);
    // Before any work: the per-project lock and the global bound.
    let lock = running(&scratch_dir);
    let _running = lock.try_lock().map_err(|_| busy())?;
    let _slot = gate.try_acquire().map_err(|_| busy())?;
    let findings: Vec<Finding> = selected
        .iter()
        .map(|&index| request.answer.findings[index].clone())
        .collect();
    let anchors = anchors(state, &findings).await;
    let (repo_dir, branch_rev, base_rev) = revisions(state, &scratch_dir).await;
    let env = VerifyEnv {
        repo_dir,
        scratch_dir,
        branch_rev,
        base_rev,
        test_command: settings.test_command.clone(),
        budget,
    };
    let routed = RouteAgents {
        state: state.clone(),
        agent: settings.agent.clone(),
    };
    let agents = agents.unwrap_or(&routed);
    let candidates: Vec<Candidate> = findings
        .into_iter()
        .zip(anchors)
        .map(|(finding, anchor)| Candidate { finding, anchor })
        .collect();
    let considered = candidates.len();
    let results = verify(&env, agents, candidates).await;
    Ok(VerifyResponse {
        scope: scope_of(&request.answer, considered, &budget),
        budget,
        attempted: results.iter().filter(|result| result.attempted).count() as u32,
        results,
    })
}

#[cfg(test)]
#[path = "review_verify_tests.rs"]
mod tests;
