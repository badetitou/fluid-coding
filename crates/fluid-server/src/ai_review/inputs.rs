//! What a run reads from the app (#319): the project's budget, the reviewed change, the agent that
//! would run, the Finding Ledger's per-rule trust and the Model for the "grounded" state. Everything
//! here only reads; the run itself is `run::review`.

use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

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
    routes::review::configured_project,
};

/// The change under review and how a run over it is bounded.
pub(super) struct Inputs {
    /// The project's root, where the ledger lives and the per-project run slot is keyed.
    pub(super) root: PathBuf,
    /// The checkout the agent reads (the review target's worktree, else the project).
    pub(super) dir: PathBuf,
    pub(super) files: Vec<FileDiff>,
    pub(super) budget: AiReviewBudget,
}

impl Inputs {
    pub(super) fn key(&self, agent: &str) -> String {
        cache_key(&self.files, &self.budget, agent)
    }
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
    let (diff_project, base, dir) = match review {
        Some(target) => (
            crate::review::reviewed_project(&project, &target.path)?,
            Some(target.base),
            target.path,
        ),
        None => (project, None, root.clone()),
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
        dir,
        files,
        budget,
    })
}

/// The default agent, with its cwd in the reviewed checkout. `Workdir::Project` never gets write
/// access (`Access::resolve`), whatever the trust mode.
pub(super) async fn default_agent(
    state: &AppState,
    dir: &std::path::Path,
) -> Result<Arc<dyn AgentPort>, String> {
    let context = RunContext {
        cwd: Some(Workdir::Project(dir.to_path_buf())),
        tools: Vec::new(),
        telemetry_key: "ai-review",
        model: None,
    };
    agents::for_run(state, None, context)
        .await
        .map_err(|error| error.to_string())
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
