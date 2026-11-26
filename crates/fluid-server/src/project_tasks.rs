//! The task board is a snapshot of the active project. Switching projects replaces it so issues
//! from the startup project cannot leak into another project's board.

use fluid_core::{Project, Task, TaskStore};

use crate::{AppState, demo, error::ApiError};

/// True while the only project is the synthesised demo fallback, whose board comes from fixtures.
pub(crate) async fn is_demo(state: &AppState, project: &Project) -> bool {
    !state.inner.projects.read().await.is_configured() && project.id == "default"
}

/// Reads a project's tasks without installing them. Indexing touches the filesystem, so it stays
/// off the async runtime and can fail before the active project changes.
async fn snapshot(project: &Project, demo_mode: bool) -> Result<Vec<Task>, ApiError> {
    if demo_mode {
        return demo::load()
            .map(|demo| demo.tasks)
            .map_err(|error| ApiError::internal(error.to_string()));
    }
    let project = project.clone();
    let data = tokio::task::spawn_blocking(move || fluid_index::load(&project))
        .await
        .map_err(|error| ApiError::internal(format!("task indexing stopped: {error}")))?
        .map_err(|error| ApiError::internal(error.to_string()))?;
    for warning in &data.warnings {
        tracing::warn!(%warning, "project tasks: indexing warning");
    }
    Ok(data.tasks)
}

/// Installs the snapshot before the project activation response is sent, so the web reload sees the
/// new board and no stale tasks from the previous project.
pub(crate) async fn replace(
    state: &AppState,
    project: &Project,
    demo_mode: bool,
) -> Result<(), ApiError> {
    let tasks = snapshot(project, demo_mode).await?;
    *state.inner.tasks.write().await = TaskStore::from_tasks(tasks);
    Ok(())
}
