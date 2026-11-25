//! HTTP surface for first-run setup: `GET /setup/status`, `POST /setup/propose`,
//! `POST /setup/apply`. Mounted under `/api` by `routes::api`.

use axum::{Json, Router, extract::State, routing::get, routing::post};
use fluid_core::{
    SetupApplyRequest, SetupApplyResult, SetupFacts, SetupPort, SetupProposal, SetupRequest,
    SetupStatus, parse_chat,
};

use crate::{
    AppState,
    error::ApiError,
    setup::{self, EnrichmentInput, FilesystemSetup},
};

pub(crate) fn api() -> Router<AppState> {
    Router::new()
        .route("/status", get(status))
        .route("/propose", post(propose))
        .route("/apply", post(apply))
}

pub(crate) async fn status(State(state): State<AppState>) -> Result<Json<SetupStatus>, ApiError> {
    let active_id = state
        .inner
        .projects
        .read()
        .await
        .active()
        .map(|project| project.id)
        .unwrap_or_default();
    state
        .setup()
        .status(&active_id, setup::llm_available())
        .map(Json)
        .map_err(ApiError::from)
}

pub(crate) async fn propose(
    Json(request): Json<SetupRequest>,
) -> Result<Json<SetupProposal>, ApiError> {
    let manifests = setup::registry_manifests();
    let enrichment = if setup::llm_available() {
        let guided = request.guided();
        let hints = request.chat_text().map(parse_chat).unwrap_or_default();
        let name = first_nonblank(&[guided.name.trim(), hints.name.as_str()])
            .unwrap_or("project")
            .to_string();
        let plugin_ids = if guided.plugins.is_empty() {
            manifests
                .iter()
                .map(|manifest| manifest.id.clone())
                .collect()
        } else {
            guided.plugins.clone()
        };
        let input = EnrichmentInput {
            text: request.chat_text().unwrap_or_default().to_string(),
            name,
            plugin_ids,
        };
        tokio::task::spawn_blocking(move || FilesystemSetup::enrich(input))
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    let facts = SetupFacts {
        known_plugins: manifests,
        enrichment,
        ..SetupFacts::default()
    };
    FilesystemSetup
        .propose(&request, &facts)
        .map(Json)
        .map_err(ApiError::from)
}

pub(crate) async fn apply(
    State(state): State<AppState>,
    Json(request): Json<SetupApplyRequest>,
) -> Result<Json<SetupApplyResult>, ApiError> {
    let manifests = setup::registry_manifests();
    let mut registry = state.inner.projects.write().await;
    let result = setup::apply_setup(&mut registry, state.setup(), request, &manifests)?;
    Ok(Json(result))
}

fn first_nonblank<'a>(values: &[&'a str]) -> Option<&'a str> {
    values
        .iter()
        .copied()
        .find(|value| !value.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_nonblank_ignores_whitespace() {
        assert_eq!(first_nonblank(&[" ", "Atlas"]), Some("Atlas"));
        assert_eq!(first_nonblank(&["", " "]), None);
    }
}
