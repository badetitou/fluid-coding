//! `GET /api/analysis/{id}/{result}`: one result of any bound analysis plugin, built-in or installed
//! (ADR-0064 R4g). The answer is the plugin's own wire shape; for a process plugin that is
//! `{ state, data }`. The review base applies as it does for `/api/structure/impact`.
//!
//! An analysis that runs only when the reviewer asks (`AnalysisPort::on_demand`, the AI review of #319)
//! answers `GET` from what it computed, or `idle`; it starts on `POST .../run` and stops on
//! `POST .../cancel`. Both reach an agent, so they are for this computer only (403 `loopback_only`).

use axum::{
    Extension, Json,
    extract::{Path, State},
    response::Response,
};
use fluid_core::AnalysisRequest;
use serde_json::{Value, json};

use crate::{
    AppState, Surface, analysis_plugins, error::ApiError, routes::review_state,
    structure_service::review_base,
};

async fn request(state: &AppState, id: &str, result: &str) -> AnalysisRequest {
    AnalysisRequest::new(&format!("{id}.{result}"))
        .against(review_base(state).await)
        .with_review(review_state::for_analysis(state).await)
}

pub(crate) async fn result(
    State(state): State<AppState>,
    Path((id, result)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    analysis_plugins::answer(&state, &id, request(&state, &id, &result).await).await
}

/// `POST /api/analysis/{id}/{result}`: a result that takes parameters (`tags.map`). The JSON body is the
/// question; the review base applies as for `GET`.
pub(crate) async fn ask(
    State(state): State<AppState>,
    Path((id, result)): Path<(String, String)>,
    Json(params): Json<Value>,
) -> Result<Response, ApiError> {
    let request = request(&state, &id, &result)
        .await
        .with_params(Some(params));
    analysis_plugins::answer(&state, &id, request).await
}

/// No surface marker (a router built without `build`) is treated as the network: fail closed.
fn loopback_only(surface: Option<Extension<Surface>>) -> Result<(), ApiError> {
    let surface = surface.map_or(Surface::Lan, |Extension(surface)| surface);
    if surface == Surface::Lan {
        return Err(ApiError::forbidden(
            "an on-demand analysis can only be started or stopped from this computer",
        )
        .with_code("loopback_only"));
    }
    Ok(())
}

pub(crate) async fn start(
    State(state): State<AppState>,
    surface: Option<Extension<Surface>>,
    Path((id, result)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    loopback_only(surface)?;
    analysis_plugins::start(&state, &id, request(&state, &id, &result).await).await
}

pub(crate) async fn cancel(
    State(state): State<AppState>,
    surface: Option<Extension<Surface>>,
    Path((id, _result)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    loopback_only(surface)?;
    let canceled = analysis_plugins::cancel(&state, &id).await?;
    Ok(Json(json!({ "canceled": canceled })))
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::{app, write_on};
    use axum::http::{Method, StatusCode};
    use serde_json::json;

    #[tokio::test]
    async fn the_map_answers_a_typed_state_and_refuses_a_bad_question() {
        let app = app();
        let uri = "/api/analysis/tags/map";
        let (status, json) = write_on(&app, Method::POST, uri, json!({ "mode": "tag" })).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["state"], "failed");
        assert_eq!(json["problem"]["code"], "no_project");
        let (status, _) = write_on(&app, Method::POST, uri, json!({ "mode": "sideways" })).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let (status, _) = write_on(&app, Method::POST, "/api/analysis/tags/nope", json!({})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
