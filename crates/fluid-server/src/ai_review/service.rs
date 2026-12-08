//! The AI review service (#319): the cache, the one-run-per-project slot and the cancel switch, over the
//! app's state. The built-in analysis plugin is a thin `AnalysisPort` over it. It is created before the
//! app state (the plugin registry needs it) and attached to the state once that exists, so the plugin
//! holds no state of its own and the registry never keeps the app alive.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, OnceLock, PoisonError, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use fluid_core::{
    AnalysisError, AnalysisOutput, AnalysisRequest,
    ai_review::{AiReviewError, flag_viewed},
};
use tokio_util::sync::CancellationToken;

use super::{
    cache::Cache,
    idle::{Agent, ready, waiting},
    inputs::{ReviewAgent, gather, ground_in_model, named_agent, rule_rates, run_agent},
    run::{Run, review},
    scratch::Scratch,
};
use crate::{AppState, app_state::Inner, projects::configured_project};

struct Slot {
    token: CancellationToken,
    conversation: String,
}

#[derive(Default)]
pub(crate) struct AiReviewService {
    host: OnceLock<Weak<Inner>>,
    cache: Mutex<Cache>,
    runs: Mutex<HashMap<PathBuf, Slot>>,
    /// Agents (by identity: id, command, model) a run was refused for with `agent_not_confinable`. The
    /// tab then says so before the click, until the agent's settings change or the server restarts.
    refused: Mutex<HashSet<String>>,
    /// A test double that stands in for the project's default agent.
    #[cfg(test)]
    pub(crate) agent: Mutex<Option<std::sync::Arc<dyn fluid_core::AgentPort>>>,
    /// The scratch directories runs were given, in order (tests check they are empty and removed).
    #[cfg(test)]
    pub(crate) scratch_dirs: Mutex<Vec<PathBuf>>,
}

/// Frees the project's run slot when the run ends, however it ends.
pub(super) struct SlotGuard<'a> {
    service: &'a AiReviewService,
    root: PathBuf,
}

impl Drop for SlotGuard<'_> {
    fn drop(&mut self) {
        self.service.runs().remove(&self.root);
    }
}

/// The root of the project that is active now, which is what keys a run.
async fn active_root(state: &AppState) -> Option<PathBuf> {
    let project = configured_project(state).await.ok()?;
    Some(crate::model_service::project_root(&project))
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unavailable(message: &str) -> AnalysisError {
    AnalysisError::Unavailable {
        code: "ai_review_unavailable",
        message: message.into(),
    }
}

impl AiReviewService {
    pub(crate) fn attach(&self, host: Weak<Inner>) {
        if self.host.set(host).is_err() {
            tracing::warn!("ai review: the service was attached twice");
        }
    }

    fn runs(&self) -> MutexGuard<'_, HashMap<PathBuf, Slot>> {
        locked(&self.runs)
    }

    fn app(&self) -> Result<AppState, AnalysisError> {
        self.host
            .get()
            .and_then(Weak::upgrade)
            .map(|inner| AppState { inner })
            .ok_or_else(|| unavailable("AI review is not available in this kernel"))
    }

    /// The agent to run in `scratch`, or, without one, only to name (never run).
    async fn agent(&self, state: &AppState, scratch: Option<&Path>) -> Result<ReviewAgent, String> {
        #[cfg(test)]
        if let Some(port) = locked(&self.agent).clone() {
            return Ok(super::inputs::review_agent(state, port));
        }
        match scratch {
            Some(dir) => run_agent(state, dir).await,
            None => named_agent(state).await,
        }
    }

    /// The answer for the current change if one was computed, else `idle` or `running`. Never starts a run.
    pub(super) async fn peek(
        &self,
        request: &AnalysisRequest,
    ) -> Result<AnalysisOutput, AnalysisError> {
        let state = self.app()?;
        let inputs = gather(&state).await?;
        let agent = self.agent(&state, None).await;
        let identity = agent
            .as_ref()
            .map(|agent| agent.identity.clone())
            .unwrap_or_default();
        let hit = locked(&self.cache).get(&inputs.key(&identity));
        match hit {
            Some(hit) if agent.is_ok() => {
                let mut answer = hit.as_ref().clone();
                flag_viewed(&mut answer, request.review_state.as_ref());
                ready(&answer)
            }
            _ => {
                let running = self.runs().contains_key(&inputs.root);
                let refused = agent
                    .as_ref()
                    .is_ok_and(|agent| locked(&self.refused).contains(&agent.identity));
                let known = match &agent {
                    Ok(agent) if refused => Agent::NotConfinable(agent),
                    Ok(agent) => Agent::Ready(agent),
                    Err(why) => Agent::Missing(why),
                };
                waiting(&inputs.budget, running, known)
            }
        }
    }

    pub(super) fn claim(
        &self,
        root: &Path,
    ) -> Result<(SlotGuard<'_>, CancellationToken, String), AnalysisError> {
        static RUNS: AtomicU64 = AtomicU64::new(0);
        let mut runs = self.runs();
        if runs.contains_key(root) {
            return Err(AnalysisError::Busy {
                message: "an AI review is already running for this project".into(),
            });
        }
        let token = CancellationToken::new();
        let conversation = format!(
            "ai-review-{}-{}",
            std::process::id(),
            RUNS.fetch_add(1, Ordering::Relaxed)
        );
        runs.insert(
            root.to_path_buf(),
            Slot {
                token: token.clone(),
                conversation: conversation.clone(),
            },
        );
        let guard = SlotGuard {
            service: self,
            root: root.to_path_buf(),
        };
        Ok((guard, token, conversation))
    }

    /// Runs the review now, because the reviewer asked, and answers when it ends: `ready` with the
    /// findings, or `failed` with a typed error. Another run on the project is a `Busy` refusal.
    pub(super) async fn start(
        &self,
        request: &AnalysisRequest,
    ) -> Result<AnalysisOutput, AnalysisError> {
        let state = self.app()?;
        let inputs = gather(&state).await?;
        let (_slot, cancel, conversation) = self.claim(&inputs.root)?;
        let failed =
            |error: AiReviewError| Ok(AnalysisOutput::Plugin(Box::new(error.into_result())));
        // The agent runs in an empty directory of its own, removed when this run ends however it ends.
        let scratch = match Scratch::create() {
            Ok(scratch) => scratch,
            Err(error) => {
                return failed(AiReviewError::AgentUnavailable(format!(
                    "no scratch directory for the agent: {error}"
                )));
            }
        };
        #[cfg(test)]
        locked(&self.scratch_dirs).push(scratch.path().to_path_buf());
        let agent = match self.agent(&state, Some(scratch.path())).await {
            Ok(agent) => agent,
            Err(why) => return failed(AiReviewError::AgentUnavailable(why)),
        };
        let key = inputs.key(&agent.identity);
        let identity = agent.identity.clone();
        let rates = rule_rates(inputs.root.clone()).await;
        let outcome = review(Run {
            agent: agent.port,
            files: &inputs.files,
            review: request.review_state.as_ref(),
            budget: inputs.budget,
            timeout: Duration::from_secs(u64::from(inputs.budget.timeout_secs)),
            rule_rates: &rates,
            conversation,
            cancel,
        })
        .await;
        match outcome {
            Ok(mut answer) => {
                // The Model and the cache belong to the project the run was started for. If the
                // reviewer switched project meanwhile, grounding against the other one's Model would
                // be wrong: the findings stay unverified and are not cached.
                if active_root(&state).await.as_deref() == Some(inputs.root.as_path()) {
                    ground_in_model(&state, &mut answer).await;
                    locked(&self.cache).put(key, answer.clone());
                } else {
                    tracing::info!(
                        "ai review: the project changed during the run; not grounded, not cached"
                    );
                }
                flag_viewed(&mut answer, request.review_state.as_ref());
                ready(&answer)
            }
            Err(error) => {
                if error == AiReviewError::AgentNotConfinable {
                    locked(&self.refused).insert(identity);
                }
                tracing::info!(code = error.code(), "ai review ended without findings");
                failed(error)
            }
        }
    }

    /// Stops the run of the project that is active now, and no other project's; `false` when it has none.
    pub(crate) async fn cancel(&self) -> bool {
        let Ok(state) = self.app() else { return false };
        let Some(root) = active_root(&state).await else {
            return false;
        };
        let runs = self.runs();
        let Some(slot) = runs.get(&root) else {
            return false;
        };
        slot.token.cancel();
        crate::agents::stop_run(&slot.conversation);
        true
    }
}
