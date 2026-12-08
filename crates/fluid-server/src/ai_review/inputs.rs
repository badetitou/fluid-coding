//! What a run reads from the app (#319): the project's budget, the reviewed change, the agent that
//! would run, the Finding Ledger's per-rule trust and the Model for the "grounded" state. Everything
//! here only reads; the run itself is `run::review`.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use fluid_core::{
    AgentPort, Anchor, FileDiff,
    ai_review::{AiReviewBudget, cache_key},
    plugins::result_shapes::{AnnotationSide, FindingState, PluginFindings},
};

use crate::{
    AppState,
    agents::{self, RunContext, Workdir},
    error::ApiError,
    model_service::{Snapshot, project_root},
    projects::configured_project,
    settings,
};

/// The change under review and how a run over it is bounded.
pub(super) struct Inputs {
    /// The project's root, where the ledger lives and the per-project run slot is keyed.
    pub(super) root: PathBuf,
    pub(super) files: Vec<FileDiff>,
    pub(super) budget: AiReviewBudget,
}

impl Inputs {
    /// What the answer is cached under: the change, the bounds, this project, and the agent as it runs.
    pub(super) fn key(&self, agent: &str) -> String {
        cache_key(
            &self.files,
            &self.budget,
            &self.root.to_string_lossy(),
            agent,
        )
    }
}

/// An agent that can run the review, with what makes its answers different from another agent's.
pub(super) struct ReviewAgent {
    pub(super) port: Arc<dyn AgentPort>,
    /// The agent's id and its saved command and model choices: part of the cache key.
    pub(super) identity: String,
}

/// The change as the Changes tab shows it: the review target against its base, else the working tree
/// against `HEAD`; paths relative to the active repo.
pub(super) async fn gather(state: &AppState) -> Result<Inputs, ApiError> {
    let project = configured_project(state).await?;
    let budget = project
        .settings
        .ai_review
        .clone()
        .unwrap_or_default()
        .budget();
    let root = project_root(&project);
    let review = state.inner.review.read().await.clone();
    let (diff_project, base) = match review {
        Some(target) => (
            crate::review::reviewed_project(&project, &target.path)?,
            Some(target.base),
        ),
        None => (project, None),
    };
    let repository = state.repository().await?;
    let files = tokio::task::spawn_blocking(move || {
        let mut warnings = Vec::new();
        let files = repository.diffs(&diff_project, base.as_deref(), &mut warnings);
        for warning in warnings {
            tracing::warn!(%warning, "ai review: diff unavailable");
        }
        files
    })
    .await
    .map_err(|error| ApiError::internal(format!("diff task stopped: {error}")))?;
    Ok(Inputs {
        root,
        files,
        budget,
    })
}

/// The default agent for a review run, confined: its cwd is `scratch` (an empty directory, never a
/// checkout and never the server's own directory), it gets an allowlisted environment, and it is refused
/// at run time unless it can be gated (`must_be_gated`).
pub(super) async fn run_agent(state: &AppState, scratch: &Path) -> Result<ReviewAgent, String> {
    resolve(state, Some(scratch)).await
}

/// The same agent, resolved only to read its name and identity (the idle state, the cache key): it is
/// never run, so it has no directory.
pub(super) async fn named_agent(state: &AppState) -> Result<ReviewAgent, String> {
    resolve(state, None).await
}

async fn resolve(state: &AppState, scratch: Option<&Path>) -> Result<ReviewAgent, String> {
    let context = RunContext {
        cwd: scratch.map(|dir| Workdir::Project(dir.to_path_buf())),
        tools: Vec::new(),
        telemetry_key: "ai-review",
        model: None,
        must_be_gated: true,
    };
    let port = agents::for_run(state, None, context)
        .await
        .map_err(|error| error.to_string())?;
    Ok(review_agent(state, port))
}

/// The agent with its identity: its id and the saved commands and model choices, so a changed model or
/// command is a new question for the cache.
pub(super) fn review_agent(state: &AppState, port: Arc<dyn AgentPort>) -> ReviewAgent {
    let settings = settings::read(&state.inner.settings_path);
    let identity = format!(
        "{}\0{}\0{}",
        port.manifest().id,
        serde_json::to_string(&settings.commands).unwrap_or_default(),
        serde_json::to_string(&settings.model_choices).unwrap_or_default(),
    );
    ReviewAgent { port, identity }
}

/// Not-useful rate per rule from the ledger; a missing or unreadable ledger is "no data", logged.
pub(super) async fn rule_rates(root: PathBuf) -> BTreeMap<String, f64> {
    let loaded = tokio::task::spawn_blocking(move || {
        fluid_index::load_ledger(&root, crate::time::now_unix())
    })
    .await;
    match loaded {
        Ok(Ok(loaded)) => fluid_core::ledger_rules(&loaded.ledger)
            .into_iter()
            .map(|rule| (rule.rule, rule.not_useful_rate))
            .collect(),
        Ok(Err(error)) => {
            tracing::warn!(%error, "ai review: ledger not read, findings keep the producer order");
            BTreeMap::new()
        }
        Err(error) => {
            tracing::warn!(%error, "ai review: ledger task stopped");
            BTreeMap::new()
        }
    }
}

/// Marks `grounded` the findings whose anchor resolves in the Model (the same check the verify route
/// makes). A Model that is not ready leaves them `unverified`: absence of the check is not a verdict.
pub(super) async fn ground_in_model(state: &AppState, answer: &mut PluginFindings) {
    let Snapshot::Ready { index, .. } = state.inner.model.snapshot().await else {
        return;
    };
    let anchors: Vec<(String, AnnotationSide, u32)> = answer
        .findings
        .iter()
        .map(|f| {
            (
                f.annotation.path.clone(),
                f.annotation.side,
                f.annotation.line,
            )
        })
        .collect();
    let resolved = tokio::task::spawn_blocking(move || {
        let index = index.lock().ok()?;
        Some(
            anchors
                .iter()
                .map(|(path, side, line)| {
                    matches!(
                        fluid_index::resolve_anchor(index.model(), path, *side, *line),
                        Anchor::Resolved(_)
                    )
                })
                .collect::<Vec<_>>(),
        )
    })
    .await
    .ok()
    .flatten();
    let Some(resolved) = resolved else {
        tracing::warn!("ai review: the grounded check stopped; findings stay unverified");
        return;
    };
    for (finding, grounded) in answer.findings.iter_mut().zip(resolved) {
        if grounded {
            finding.state = FindingState::Grounded;
        }
    }
}
