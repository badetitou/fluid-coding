//! `GET /api/analysis/{id}/{result}`: one result of any bound analysis plugin, built-in or installed
//! (ADR-0064 R4g). The answer is the plugin's own wire shape; for a process plugin that is
//! `{ state, data }`. The review base applies as it does for `/api/structure/impact`.

use axum::{
    extract::{Path, State},
    response::Response,
};
use fluid_core::AnalysisRequest;

use crate::{
    AppState, analysis_plugins, error::ApiError, routes::review_state,
    structure_service::review_base,
};

pub(crate) async fn result(
    State(state): State<AppState>,
    Path((id, result)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let request = AnalysisRequest::new(&format!("{id}.{result}"))
        .against(review_base(&state).await)
        .with_review(review_state::for_analysis(&state).await);
    analysis_plugins::answer(&state, &id, request).await
}
