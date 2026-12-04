//! Git worktrees of the active repo, with the task each one was started for.

use axum::{Json, extract::State};
use serde::Serialize;

use crate::{AppState, error::ApiError};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorktreeView {
    path: String,
    branch: Option<String>,
    ahead: Option<u32>,
    is_main: bool,
    task_key: Option<String>,
}

pub(crate) async fn list(
    State(state): State<AppState>,
) -> Result<Json<Vec<WorktreeView>>, ApiError> {
    let workspace = state.workspace().await;
    let base = workspace.base.clone();
    let project = {
        let registry = state.inner.projects.read().await;
        if !registry.is_configured() {
            return Ok(Json(Vec::new()));
        }
        registry
            .active()
            .ok_or_else(|| ApiError::internal("configured project has no active entry"))?
    };
    let keys: Vec<String> = workspace
        .tasks
        .read()
        .await
        .values()
        .map(|task| task.key.clone())
        .collect();
    let repository = state.repository().await?;
    let entries = tokio::task::spawn_blocking(move || repository.list_worktrees(&project, &base))
        .await
        .map_err(|error| ApiError::internal(format!("worktree task stopped: {error}")))?
        .map_err(|error| {
            tracing::warn!(%error, "worktrees: listing failed");
            ApiError::bad_request(error)
        })?;
    Ok(Json(
        entries
            .into_iter()
            .map(|entry| WorktreeView {
                task_key: fluid_index::linked_task_key(
                    &entry.path,
                    keys.iter().map(String::as_str),
                )
                .map(str::to_string),
                path: entry.path.to_string_lossy().into_owned(),
                branch: entry.branch,
                ahead: entry.ahead,
                is_main: entry.is_main,
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn lists_nothing_when_no_project_is_configured() {
        let (status, body) = get("/api/worktrees").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, serde_json::json!([]));
    }
}
