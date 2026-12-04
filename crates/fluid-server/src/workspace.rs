//! One replaceable workspace snapshot. Switching projects rebuilds it so no derived fact — warnings,
//! changed files or tasks — can leak from the previous project.

use std::sync::Arc;

use fluid_core::{Project, TaskStore};
use fluid_index::{DEFAULT_BASE, DemoFields};
use tokio::sync::RwLock;

use crate::{AppState, demo, error::ApiError};

/// Everything served for one project. The whole value is swapped on activation; per-request reads
/// clone its `Arc` and never see a half-updated project.
pub(crate) struct WorkspaceSnapshot {
    pub(crate) data_source: &'static str,
    pub(crate) warnings: Vec<String>,
    pub(crate) generation: String,
    /// The branch the changes are measured against: the active repo's default branch.
    pub(crate) base: String,
    pub(crate) changed_files: Vec<String>,
    pub(crate) tasks: RwLock<TaskStore>,
}

impl WorkspaceSnapshot {
    pub(crate) fn new(fields: DemoFields, data_source: &'static str, base: String) -> Self {
        let DemoFields {
            changed,
            tasks,
            generation,
            warnings,
        } = fields;
        Self {
            data_source,
            warnings,
            generation,
            base,
            changed_files: changed.files,
            tasks: RwLock::new(TaskStore::from_tasks(tasks)),
        }
    }
}

/// True while the only project is the synthesised demo fallback, whose snapshot comes from fixtures.
pub(crate) async fn is_demo(state: &AppState, project: &Project) -> bool {
    !state.inner.projects.read().await.is_configured() && project.id == "default"
}

/// The base branch changes are measured against for `project`: the shared pull-request resolution
/// (declared default branch, then the checked-out branch, then `DEFAULT_BASE`). Git runs here, so it
/// stays off the async runtime; a failed lookup falls back to `DEFAULT_BASE` and is logged.
pub(crate) async fn base_for(state: &AppState, project: &Project) -> String {
    let Ok(repository) = state.repository().await else {
        tracing::warn!("no Workspace plugin bound: diffs use the default base");
        return DEFAULT_BASE.to_string();
    };
    let project = project.clone();
    tokio::task::spawn_blocking(move || repository.pull_request_base(&project))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "base resolution stopped: diffs use the default base");
            DEFAULT_BASE.to_string()
        })
}

/// Reads a project's workspace without installing it. Indexing touches the filesystem, so it stays
/// off the async runtime and can fail before the active project changes.
async fn load(
    state: &AppState,
    project: &Project,
    demo_mode: bool,
) -> Result<(DemoFields, &'static str, String), ApiError> {
    let base = base_for(state, project).await;
    if demo_mode {
        let fields: DemoFields = demo::load()
            .map_err(|error| ApiError::internal(error.to_string()))?
            .into();
        return Ok((fields, "demo", base));
    }
    let project = project.clone();
    let repository = state.repository().await?;
    let data =
        tokio::task::spawn_blocking(move || fluid_index::load(&project, repository.as_ref()))
            .await
            .map_err(|error| ApiError::internal(format!("workspace indexing stopped: {error}")))?
            .map_err(|error| ApiError::internal(error.to_string()))?;
    Ok((data.into_demo_fields(), "real", base))
}

/// Installs the new snapshot before the activation response is sent, so the web reload sees the
/// project's own board and status facts and no stale data from the previous project.
pub(crate) async fn replace(
    state: &AppState,
    project: &Project,
    demo_mode: bool,
) -> Result<(), ApiError> {
    let (fields, data_source, base) = load(state, project, demo_mode).await?;
    for warning in &fields.warnings {
        tracing::warn!(%warning, "project workspace: indexing warning");
    }
    let next = Arc::new(WorkspaceSnapshot::new(fields, data_source, base));
    // Drain writes to the outgoing snapshot before swapping, so a task write that started
    // under the previous project cannot be lost or land in the new one.
    let mut current = state.inner.workspace.write().await;
    let previous = current.clone();
    let _tasks = previous.tasks.write().await;
    *current = next;
    // Back to the project's own checkout: the review target belonged to the previous project.
    *state.inner.review.write().await = None;
    drop(_tasks);
    drop(current);
    crate::model_service::follow_project(state, project, demo_mode).await;
    // The new project's installed plugins replace the previous project's in the registry.
    let root = (!demo_mode).then(|| crate::plugin_registry::plugin_root(project));
    crate::plugin_registry::refresh(state, root).await;
    Ok(())
}
