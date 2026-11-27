//! Working-tree diffs and the server's own checks.

use axum::{Json, extract::State};
use fluid_core::{
    ChangeTreeNode, CheckFacts, CheckResult, FileDiff, TagStatus, derive_checks, shape_change_tree,
};
use serde::Serialize;

use crate::{AppState, error::ApiError};

/// One batched answer: the flat diffs and the same files shaped as a tree by `fluid-core`.
#[derive(Debug, Serialize)]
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
    let mut warnings = Vec::new();
    let files = fluid_index::collect_diffs(&project, base.as_deref(), &mut warnings);
    for warning in warnings {
        tracing::warn!(%warning, "changes: diff unavailable");
    }
    let tree = shape_change_tree(&files);
    Ok(Json(ChangesResponse { files, tree }))
}

pub(crate) async fn checks(State(state): State<AppState>) -> Json<Vec<CheckResult>> {
    let workspace = state.workspace().await;
    let proposed_tags = workspace
        .tags
        .read()
        .await
        .values()
        .filter(|tag| tag.status == TagStatus::Proposed)
        .count();
    Json(derive_checks(&CheckFacts {
        index_warnings: &workspace.warnings,
        proposed_tags,
    }))
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn checks_name_the_index_and_tag_facts() {
        let (status, body) = get("/api/checks").await;
        assert_eq!(status, StatusCode::OK);
        let ids: Vec<&str> = body
            .as_array()
            .expect("checks array")
            .iter()
            .filter_map(|check| check["id"].as_str())
            .collect();
        assert_eq!(ids, ["index", "tags"]);
    }

    #[tokio::test]
    async fn changes_answer_with_empty_lists_even_without_a_project() {
        let (status, body) = get("/api/changes").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, serde_json::json!({ "files": [], "tree": [] }));
    }
}
