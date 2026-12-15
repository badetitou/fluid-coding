//! `GET /api/session-analysis/timeline?ids=`: the selected sessions as the coding-agent-timeline
//! dataset (`docs/contracts/cat-timeline.md`). The trace is resolved exactly as for the graph and
//! trace routes; the pure core maps it; this route only adds the project name and the clock.

use axum::{
    Json,
    extract::{Query, State},
};
use fluid_core::session_graph::{CatDataset, CatError, CatOptions, cat_dataset};
use serde::Deserialize;

use super::session_analysis::parse_ids;
use crate::{AppState, error::ApiError};

#[derive(Debug, Deserialize)]
pub(crate) struct TimelineQuery {
    ids: String,
}

pub(crate) async fn timeline(
    State(state): State<AppState>,
    Query(query): Query<TimelineQuery>,
) -> Result<Json<CatDataset>, ApiError> {
    let ids = parse_ids(&query.ids, 20, "ids")?;
    let Some(project) = state.inner.projects.read().await.active() else {
        return Err(ApiError::not_found("no active project"));
    };
    let project = project.name;
    let trace = super::session_trace::resolve_trace(&state, ids).await?;
    let options = CatOptions {
        project,
        built: Some(crate::time::now_iso()),
    };
    cat_dataset(&trace, &options)
        .map(Json)
        .map_err(timeline_error)
}

/// A selection the timeline cannot draw is a valid request on an unusable analysis: 422, with the
/// stable code the page matches on.
fn timeline_error(error: CatError) -> ApiError {
    ApiError::unprocessable(error.to_string()).with_code(error.code())
}
