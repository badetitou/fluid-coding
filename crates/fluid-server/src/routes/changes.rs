//! Working-tree diffs and the server's own checks.

use axum::{Json, extract::State};
use fluid_core::{
    ChangeTreeNode, CheckFacts, CheckResult, FileDiff, derive_checks, shape_change_tree,
};
use serde::{Deserialize, Serialize};

use crate::{AppState, error::ApiError};

/// One batched answer: the flat diffs and the same files shaped as a tree by `fluid-core`.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangesResponse {
    pub files: Vec<FileDiff>,
    pub tree: Vec<ChangeTreeNode>,
}

/// Per-file diffs against HEAD for the active project. Without a configured project there is no
/// repo to diff, so the list is empty.
///
/// While a branch is under review, the diff is that branch's checkout against its base instead.
pub(crate) async fn changes(
    State(state): State<AppState>,
) -> Result<Json<ChangesResponse>, ApiError> {
    let Some(project) = state.inner.projects.read().await.active() else {
        return Ok(Json(ChangesResponse {
            files: Vec::new(),
            tree: Vec::new(),
        }));
    };
    let review = state.inner.review.read().await.clone();
    let (project, base) = match review {
        Some(target) => (
            crate::review::reviewed_project(&project, &target.path)?,
            Some(target.base),
        ),
        None => (project, None),
    };
    let repository = state.repository().await?;
    let (files, warnings) = tokio::task::spawn_blocking(move || {
        let mut warnings = Vec::new();
        let files = repository.diffs(&project, base.as_deref(), &mut warnings);
        (files, warnings)
    })
    .await
    .map_err(|error| ApiError::internal(format!("diff task stopped: {error}")))?;
    for warning in warnings {
        tracing::warn!(%warning, "changes: diff unavailable");
    }
    let tree = shape_change_tree(&files);
    Ok(Json(ChangesResponse { files, tree }))
}

pub(crate) async fn checks(State(state): State<AppState>) -> Json<Vec<CheckResult>> {
    let workspace = state.workspace().await;
    Json(derive_checks(&CheckFacts {
        index_warnings: &workspace.warnings,
    }))
}

#[cfg(test)]
mod tests {
    use super::ChangesResponse;
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    const RESPONSE_FIXTURE: &str =
        include_str!("../../../../fixtures/contracts/changes-response.json");

    #[test]
    fn shared_changes_response_fixture_matches_the_rust_contract() {
        let response: ChangesResponse = serde_json::from_str(RESPONSE_FIXTURE).expect("fixture");
        assert_eq!(response.files.len(), 1);
        assert_eq!(response.files[0].path, "repo/src/a/b/one.ts");
        assert_eq!(response.tree[0].label, "repo/src/a/b/");
        assert_eq!(
            response.tree[0].children[0].status,
            Some(fluid_core::DiffStatus::Modified)
        );
        let expected: serde_json::Value = serde_json::from_str(RESPONSE_FIXTURE).expect("json");
        assert_eq!(
            serde_json::to_value(&response).expect("serialize"),
            expected,
            "serde round-trip keeps the shared wire shape"
        );
    }

    #[tokio::test]
    async fn checks_name_the_index_fact() {
        let (status, body) = get("/api/checks").await;
        assert_eq!(status, StatusCode::OK);
        let ids: Vec<&str> = body
            .as_array()
            .expect("checks array")
            .iter()
            .filter_map(|check| check["id"].as_str())
            .collect();
        assert_eq!(ids, ["index"]);
    }

    #[tokio::test]
    async fn changes_answer_with_empty_lists_even_without_a_project() {
        let (status, body) = get("/api/changes").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, serde_json::json!({ "files": [], "tree": [] }));
    }
}
