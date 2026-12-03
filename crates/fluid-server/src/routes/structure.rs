//! `GET /api/structure/matrix`: the layer × domain matrix of the branch under review, or of the active
//! project. `structure` runs as a bounded subprocess (ADR-0061); the result is cached under the clean
//! `HEAD` commit, so the tab reads the matrix without recomputing it per request. Failures keep their
//! bridge code (for example `structure_not_installed`) so the page can explain them.

use std::{path::PathBuf, sync::Arc};

use axum::{Json, extract::State};
use fluid_core::StructureMatrix;
use fluid_index::{StructureBridgeError, analyze_worktree, clean_head_commit};

use super::review_tabs::project_root;
use crate::{AppState, error::ApiError};

/// The branch under review wins; otherwise the active project's root.
async fn analysed_root(state: &AppState) -> Result<PathBuf, ApiError> {
    if let Some(target) = state.inner.review.read().await.clone() {
        return Ok(target.path);
    }
    project_root(state).await.ok_or_else(|| {
        ApiError::unprocessable("no project is configured").with_code("structure_no_project")
    })
}

/// `<dir>@<commit>` while the directory is clean, `None` when it has no clean commit to key on.
async fn cache_key(root: PathBuf) -> Result<Option<String>, ApiError> {
    tokio::task::spawn_blocking(move || {
        clean_head_commit(&root).map(|head| format!("{}@{head}", root.display()))
    })
    .await
    .map_err(|error| ApiError::internal(format!("structure cache check stopped: {error}")))
}

pub(super) async fn matrix(
    State(state): State<AppState>,
) -> Result<Json<StructureMatrix>, ApiError> {
    let root = analysed_root(&state).await?;
    let key = cache_key(root.clone()).await?;

    if let Some(key) = &key
        && let Some(cached) = state.inner.structure.lock().await.get(key)
    {
        return Ok(Json((*cached).clone()));
    }

    let analysed = root.clone();
    let matrix = tokio::task::spawn_blocking(move || analyze_worktree(&analysed))
        .await
        .map_err(|error| ApiError::internal(format!("structure analysis stopped: {error}")))?
        .map_err(structure_error)?;
    let matrix = Arc::new(matrix);
    // Store only if the checkout is still clean at the same commit: an edit made during the analysis
    // would otherwise leave a dirty-state matrix under the clean key.
    if let Some(key) = key
        && cache_key(root).await? == Some(key.clone())
    {
        state
            .inner
            .structure
            .lock()
            .await
            .store(key, Arc::clone(&matrix));
    }
    Ok(Json((*matrix).clone()))
}

/// Missing or unsupported Structure is the user's setup to fix (422); a timed-out, failed or invalid
/// analysis is an upstream failure (502); a temporary-directory failure is ours (500).
fn structure_error(error: StructureBridgeError) -> ApiError {
    let code = error.code();
    let message = error.to_string();
    let api = match error {
        StructureBridgeError::NotInstalled
        | StructureBridgeError::UnsupportedVersion { .. }
        | StructureBridgeError::VersionProbe { .. } => ApiError::unprocessable(message),
        StructureBridgeError::Temporary { .. } => ApiError::internal(message),
        _ => ApiError::bad_gateway(message),
    };
    api.with_code(code)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use axum::{http::StatusCode, response::IntoResponse};
    use fluid_index::{StructureBridgeError, StructureVersion};

    use super::structure_error;
    use crate::{AppState, routes::test_support::get_on};

    #[test]
    fn a_missing_structure_is_a_setup_refusal_with_its_code() {
        let response = structure_error(StructureBridgeError::NotInstalled).into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let old = structure_error(StructureBridgeError::UnsupportedVersion {
            found: StructureVersion::new(0, 1, 0),
        })
        .into_response();
        assert_eq!(old.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[test]
    fn a_timeout_is_an_upstream_failure() {
        let response = structure_error(StructureBridgeError::Timeout {
            operation: "analyze",
            seconds: 30,
        })
        .into_response();
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    }

    #[tokio::test]
    async fn without_a_configured_project_the_matrix_is_refused_with_a_code() {
        let root =
            std::env::temp_dir().join(format!("fluid-structure-route-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("workspace");
        let app = crate::app(AppState::try_new_in(root.clone()).expect("state"));
        let (status, body) = get_on(&app, "/api/structure/matrix").await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["code"], "structure_no_project");
        let _ = fs::remove_dir_all(root);
    }
}
