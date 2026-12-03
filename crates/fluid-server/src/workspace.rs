//! One replaceable workspace snapshot. Switching projects rebuilds it so no derived fact — graph,
//! matrix, warnings, changed files or cached analysis — can leak from the previous project.

use std::sync::{Arc, OnceLock};

use fluid_core::{
    CodeGraph, CodeMatrix, Impact, ImpactRequest, MatrixSpec, Project, TagIndex, TaskStore,
    analyze_impact, build_matrix,
};
use fluid_index::{DemoFields, ModelAnalysis};
use tokio::sync::{OnceCell, RwLock};

use crate::{AppState, demo, error::ApiError};

/// Which ref the Analysis delta compares against. Serialised into `/api/model/analysis`.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BaselineView {
    /// `review`, `head` or `none`.
    pub(crate) source: String,
    #[serde(rename = "ref")]
    pub(crate) reference: Option<String>,
    pub(crate) note: Option<String>,
}

/// One computed baseline for the generation, or an explicit miss. Never guessed counts.
#[derive(Clone)]
pub(crate) struct BaselineSnapshot {
    pub(crate) view: BaselineView,
    pub(crate) analysis: Option<ModelAnalysis>,
}

/// Everything served for one project. The whole value is swapped on activation; per-request reads
/// clone its `Arc` and never see a half-updated project.
pub(crate) struct WorkspaceSnapshot {
    pub(crate) data_source: &'static str,
    pub(crate) warnings: Vec<String>,
    pub(crate) generation: String,
    pub(crate) graph: CodeGraph,
    pub(crate) spec: MatrixSpec,
    pub(crate) matrix: CodeMatrix,
    pub(crate) impact: Impact,
    pub(crate) changed_files: Vec<String>,
    pub(crate) changed_symbols: Vec<String>,
    /// Analysis is computed on first request and dropped with the snapshot, not reused across
    /// projects with different graphs.
    pub(crate) analysis: OnceLock<ModelAnalysis>,
    /// The serialized `CodeGraphView` for the Structure graph tab, built on first request.
    pub(crate) code_graph: OnceLock<axum::body::Bytes>,
    /// Baseline for the signed delta, resolved once per generation (forge + git + index).
    pub(crate) baseline: OnceCell<BaselineSnapshot>,
    pub(crate) tags: RwLock<TagIndex>,
    pub(crate) tasks: RwLock<TaskStore>,
}

impl WorkspaceSnapshot {
    pub(crate) fn new(fields: DemoFields, data_source: &'static str) -> Self {
        let DemoFields {
            graph,
            spec,
            changed,
            tags,
            tasks,
            generation,
            warnings,
        } = fields;
        let matrix = build_matrix(&graph, &spec, &generation);
        let impact = analyze_impact(
            &graph,
            &spec,
            &ImpactRequest {
                base: "main".into(),
                head: None,
                changed_files: changed.files.clone(),
                changed_symbols: changed.symbols.clone(),
                max_depth: 3,
            },
        );
        Self {
            data_source,
            warnings,
            generation,
            graph,
            spec,
            matrix,
            impact,
            changed_files: changed.files,
            changed_symbols: changed.symbols,
            analysis: OnceLock::new(),
            code_graph: OnceLock::new(),
            baseline: OnceCell::new(),
            tags: RwLock::new(TagIndex::from_tags(tags)),
            tasks: RwLock::new(TaskStore::from_tasks(tasks)),
        }
    }
}

/// True while the only project is the synthesised demo fallback, whose snapshot comes from fixtures.
pub(crate) async fn is_demo(state: &AppState, project: &Project) -> bool {
    !state.inner.projects.read().await.is_configured() && project.id == "default"
}

/// Reads a project's workspace without installing it. Indexing touches the filesystem, so it stays
/// off the async runtime and can fail before the active project changes.
async fn load(project: &Project, demo_mode: bool) -> Result<(DemoFields, &'static str), ApiError> {
    if demo_mode {
        let fields: DemoFields = demo::load()
            .map_err(|error| ApiError::internal(error.to_string()))?
            .into();
        return Ok((fields, "demo"));
    }
    let project = project.clone();
    let data = tokio::task::spawn_blocking(move || fluid_index::load(&project))
        .await
        .map_err(|error| ApiError::internal(format!("workspace indexing stopped: {error}")))?
        .map_err(|error| ApiError::internal(error.to_string()))?;
    Ok((data.into_demo_fields(), "real"))
}

/// Installs the new snapshot before the activation response is sent, so the web reload sees the
/// project's own board, graph and status facts and no stale data from the previous project.
pub(crate) async fn replace(
    state: &AppState,
    project: &Project,
    demo_mode: bool,
) -> Result<(), ApiError> {
    let (fields, data_source) = load(project, demo_mode).await?;
    for warning in &fields.warnings {
        tracing::warn!(%warning, "project workspace: indexing warning");
    }
    let next = Arc::new(WorkspaceSnapshot::new(fields, data_source));
    // Drain writes to the outgoing snapshot before swapping, so a tag or task write that started
    // under the previous project cannot be lost or land in the new one.
    let mut current = state.inner.workspace.write().await;
    let previous = current.clone();
    let _tags = previous.tags.write().await;
    let _tasks = previous.tasks.write().await;
    *current = next;
    // Back to the project's own checkout: the review target belonged to the previous project.
    *state.inner.review.write().await = None;
    Ok(())
}
