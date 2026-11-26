//! Working-tree diffs and the server's own checks.

use axum::{Json, extract::State};
use fluid_core::{CheckFacts, CheckResult, FileDiff, TagStatus, derive_checks};

use crate::AppState;

/// Per-file diffs against HEAD for the active project. Without a configured project there is no
/// repo to diff, so the list is empty.
pub(crate) async fn changes(State(state): State<AppState>) -> Json<Vec<FileDiff>> {
    let Some(project) = state.inner.projects.read().await.active() else {
        return Json(Vec::new());
    };
    let mut warnings = Vec::new();
    let files = fluid_index::collect_diffs(&project, &mut warnings);
    for warning in warnings {
        tracing::warn!(%warning, "changes: diff unavailable");
    }
    Json(files)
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
    async fn changes_answer_with_a_list_even_without_a_project() {
        let (status, body) = get("/api/changes").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.is_array());
    }
}
