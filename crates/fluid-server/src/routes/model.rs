//! `/api/model/*`: the project's code model, built in the background (ADR-0063 R2).

use axum::{Json, extract::State};
use fluid_core::{ModelAnalysis, ModelStatus};

use crate::{AppState, error::ApiError};

/// `GET /api/model/status`: never waits for a build.
pub(crate) async fn status(State(state): State<AppState>) -> Json<ModelStatus> {
    Json(state.inner.model.status().await)
}

/// `GET /api/model/analysis`: cycles, top degrees and unused entities, once per generation.
pub(crate) async fn analysis(
    State(state): State<AppState>,
) -> Result<Json<ModelAnalysis>, ApiError> {
    let analysis = state.inner.model.analysis().await?;
    Ok(Json(analysis.as_ref().clone()))
}

/// `POST /api/model/refresh`: incremental update from the checkout; a new generation only when a
/// file changed.
pub(crate) async fn refresh(State(state): State<AppState>) -> Result<Json<ModelStatus>, ApiError> {
    Ok(Json(state.inner.model.refresh().await?))
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn status_answers_at_once_without_a_project() {
        let (status, json) = get("/api/model/status").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["state"], "failed");
        assert_eq!(json["errorCode"], "no_project");
    }

    #[tokio::test]
    async fn analysis_is_refused_until_the_model_is_ready() {
        let (status, _) = get("/api/model/analysis").await;
        assert_ne!(status, StatusCode::OK);
    }
}
