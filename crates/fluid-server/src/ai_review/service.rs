//! The AI review service (#319): the cache, the one-run-per-project slot and the cancel switch, over the
//! app's state. The built-in analysis plugin is a thin `AnalysisPort` over it. It is created before the
//! app state (the plugin registry needs it) and attached to the state once that exists, so the plugin
//! holds no state of its own and the registry never keeps the app alive.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, OnceLock, PoisonError, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use fluid_core::{
    AnalysisError, AnalysisOutput, AnalysisRequest, AnalysisState, OnDemandIdle, OnDemandLimit,
    PluginResult,
    ai_review::{AiReviewBudget, AiReviewError, flag_viewed},
    plugins::result_shapes::PluginFindings,
};
use tokio_util::sync::CancellationToken;

use super::{
    cache::Cache,
    inputs::{Inputs, ReviewAgent, default_agent, gather, ground_in_model, rule_rates},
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

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unavailable(message: &str) -> AnalysisError {
    AnalysisError::Unavailable {
        code: "ai_review_unavailable",
        message: message.into(),
    }
}

fn limits(budget: &AiReviewBudget) -> Vec<OnDemandLimit> {
    let limit = |label: &str, value: String| OnDemandLimit {
        label: label.into(),
        value,
    };
    vec![
        limit("Files", budget.max_files.to_string()),
        limit("Diff", format!("{} KiB", budget.max_diff_bytes / 1024)),
        limit("Timeout", format!("{} s", budget.timeout_secs)),
        limit("Findings", budget.max_findings.to_string()),
    ]
}

fn ready(answer: &PluginFindings) -> Result<AnalysisOutput, AnalysisError> {
    let data = serde_json::to_value(answer).map_err(|error| AnalysisError::Internal {
        code: None,
        message: format!("the AI review answer could not be written: {error}"),
    })?;
    Ok(AnalysisOutput::Plugin(Box::new(PluginResult {
        state: AnalysisState::Ready,
        data,
    })))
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

    async fn agent(&self, state: &AppState, scratch: Option<&Path>) -> Result<ReviewAgent, String> {
        #[cfg(test)]
        if let Some(port) = locked(&self.agent).clone() {
            return Ok(super::inputs::review_agent(state, port));
        }
        default_agent(state, scratch).await
    }

    /// What the tab shows before the click, or while a run is going.
    fn waiting(
        &self,
        inputs: &Inputs,
        agent: &Result<ReviewAgent, String>,
    ) -> Result<AnalysisOutput, AnalysisError> {
        let (name, notice) = match agent {
            Ok(agent) => {
                let label = agent.port.manifest().label;
                let notice = format!(
                    "This sends the diff of the changed files (secret-looking files are left out) to {label}."
                );
                (Some(label), notice)
            }
            Err(why) => (
                None,
                format!("No agent can run, so the review cannot start: {why}"),
            ),
        };
        let state = if self.runs().contains_key(&inputs.root) {
            AnalysisState::Running
        } else {
            AnalysisState::Idle
        };
        let idle = OnDemandIdle {
            agent: name,
            notice,
            limits: limits(&inputs.budget),
        };
        let data = serde_json::to_value(idle).map_err(|error| AnalysisError::Internal {
            code: None,
            message: format!("the AI review state could not be written: {error}"),
        })?;
        Ok(AnalysisOutput::Plugin(Box::new(PluginResult {
            state,
            data,
        })))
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
            _ => self.waiting(&inputs, &agent),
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
                ground_in_model(&state, &mut answer).await;
                locked(&self.cache).put(key, answer.clone());
                flag_viewed(&mut answer, request.review_state.as_ref());
                ready(&answer)
            }
            Err(error) => {
                tracing::info!(code = error.code(), "ai review ended without findings");
                failed(error)
            }
        }
    }

    /// Stops the run of the project that is active now, and no other project's; `false` when it has none.
    pub(crate) async fn cancel(&self) -> bool {
        let Ok(state) = self.app() else { return false };
        let Ok(project) = configured_project(&state).await else {
            return false;
        };
        let root = crate::model_service::project_root(&project);
        let runs = self.runs();
        let Some(slot) = runs.get(&root) else {
            return false;
        };
        slot.token.cancel();
        crate::agents::stop_run(&slot.conversation);
        true
    }
}
