//! Miller columns for the code page: packages → classes → methods, plus the selected class's source.

use axum::{
    Json,
    extract::{Query, State},
};
use fluid_core::{MillerListing, miller_listing, validate_relative_path};
use serde::{Deserialize, Serialize};

use crate::{AppState, error::ApiError};

/// Source is capped so one huge file cannot flood the response.
const MAX_CODE_LINES: usize = 2_000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MillerQuery {
    package: Option<String>,
    class: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct CodeLine {
    n: usize,
    text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MillerResponse {
    #[serde(flatten)]
    listing: MillerListing,
    file: Option<String>,
    code: Vec<CodeLine>,
}

pub(crate) async fn get(
    State(state): State<AppState>,
    Query(query): Query<MillerQuery>,
) -> Result<Json<MillerResponse>, ApiError> {
    let listing = {
        let workspace = state.workspace().await;
        let tags = workspace.tags.read().await;
        miller_listing(
            &workspace.graph,
            &tags,
            query.package.as_deref(),
            query.class.as_deref(),
        )
    };
    let file = listing
        .selected_class
        .as_ref()
        .and_then(|key| listing.classes.iter().find(|class| &class.key == key))
        .map(|class| class.file.clone())
        .filter(|file| !file.is_empty());
    let code = match &file {
        Some(file) => read_source(&state, file).await?,
        None => Vec::new(),
    };
    Ok(Json(MillerResponse {
        listing,
        file,
        code,
    }))
}

/// `repo-key/relative/path` → the repo's source lines. The path must stay inside its repo.
async fn read_source(state: &AppState, file: &str) -> Result<Vec<CodeLine>, ApiError> {
    // Demo mode has no repo on disk, so there is no source to show: an empty slice, not an error.
    let registry = state.inner.projects.read().await;
    if !registry.is_configured() {
        return Ok(Vec::new());
    }
    let project = registry
        .active()
        .ok_or_else(|| ApiError::internal("configured project has no active entry"))?;
    let (repo_key, relative) = file
        .split_once('/')
        .ok_or_else(|| ApiError::internal(format!("file key `{file}` has no repo prefix")))?;
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == repo_key)
        .ok_or_else(|| ApiError::internal(format!("repo `{repo_key}` is not configured")))?;
    validate_relative_path(relative, false, "file").map_err(ApiError::bad_request)?;
    let path = std::path::Path::new(&project.workspace_root)
        .join(repo.local_path().unwrap_or("."))
        .join(relative);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| ApiError::internal(format!("cannot read `{file}`: {error}")))?;
    Ok(text
        .lines()
        .take(MAX_CODE_LINES)
        .enumerate()
        .map(|(index, line)| CodeLine {
            n: index + 1,
            text: line.to_string(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn lists_packages_and_source_arrays_for_the_default_selection() {
        let (status, body) = get("/api/miller").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body["packages"].is_array());
        assert!(body["classes"].is_array());
        assert!(body["code"].is_array());
    }

    #[tokio::test]
    async fn an_unknown_class_key_falls_back_to_the_first_class() {
        let (status, body) = get("/api/miller?class=does-not-exist").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body["selectedClass"],
            body["classes"]
                .get(0)
                .map_or(serde_json::Value::Null, |class| class["key"].clone())
        );
    }
}
