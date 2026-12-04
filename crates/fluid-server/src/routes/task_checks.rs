//! One grouped read for the Board's GitHub CI icons (#122). The browser asks for the visible keys
//! once per board refresh; this route never reads the forge for one card at a time.

use axum::{
    Json,
    extract::{Query, State},
};
use fluid_core::{TaskChecks, TaskSource};
use serde::Deserialize;

use crate::{AppState, error::ApiError};

/// Guard against an unbounded query: a board shows a bounded number of cards anyway.
const MAX_KEYS: usize = 100;

#[derive(Debug, Deserialize)]
pub(crate) struct TaskChecksQuery {
    keys: String,
}

pub(crate) async fn task_checks(
    State(state): State<AppState>,
    Query(query): Query<TaskChecksQuery>,
) -> Result<Json<TaskChecks>, ApiError> {
    let keys: Vec<String> = query
        .keys
        .split(',')
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(str::to_string)
        .collect();
    if keys.len() > MAX_KEYS {
        return Err(ApiError::bad_request("too many task keys"));
    }
    let tasks = {
        let workspace = state.workspace().await;
        let tasks = workspace.tasks.read().await;
        keys.iter()
            .filter_map(|key| tasks.get(key).cloned())
            .filter(|task| task.source == TaskSource::Github)
            .collect::<Vec<_>>()
    };
    let Some(target) = super::task_forge::resolve(&state, Some(TaskSource::Github)).await? else {
        return Ok(Json(TaskChecks::default()));
    };
    if !target.connected {
        return Ok(Json(TaskChecks::default()));
    }
    let forge = crate::forge::bind(&state, target.kind)
        .await
        .map_err(|error| ApiError::forge(error, ApiError::bad_gateway))?;
    let checks = forge
        .linked_check_states(&target.slug, &tasks)
        .await
        .map_err(|error| {
            tracing::warn!(%error, "forge: cannot read the board's CI states");
            ApiError::forge(error, ApiError::bad_gateway)
        })?;
    Ok(Json(TaskChecks { checks }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::routes::test_support::get;

    #[tokio::test]
    async fn a_route_without_a_forge_answers_an_empty_map_not_a_success() {
        let (status, body) = get("/api/tasks/checks?keys=github%3Ao%2Fr%231").await;
        assert_eq!(status, reqwest::StatusCode::OK);
        assert_eq!(body, json!({ "checks": {} }));
    }

    #[tokio::test]
    async fn the_route_refuses_an_unbounded_batch() {
        let keys = (1..=MAX_KEYS + 1)
            .map(|number| format!("github:o/r#{number}"))
            .collect::<Vec<_>>()
            .join(",");
        let (status, _) = get(&format!("/api/tasks/checks?keys={}", urlencode(&keys))).await;
        assert_eq!(status, reqwest::StatusCode::BAD_REQUEST);
    }

    fn urlencode(value: &str) -> String {
        value
            .replace(':', "%3A")
            .replace('/', "%2F")
            .replace('#', "%23")
            .replace(',', "%2C")
    }
}
