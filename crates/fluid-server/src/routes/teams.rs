//! `GET`/`PUT /api/teams`: agent teams of the active project, stored in `.fluid/teams.json`.
//! Provider ids are validated against the agent plugin registry, never a hard-coded list.

use std::path::PathBuf;

use axum::{Json, extract::State};
use fluid_core::{PluginKind, TeamsDocument};

use crate::{AppState, agents, error::ApiError};

pub(super) async fn workspace_root(state: &AppState) -> Result<PathBuf, ApiError> {
    let registry = state.inner.projects.read().await;
    match registry.active() {
        Some(project) if registry.is_configured() => Ok(PathBuf::from(project.workspace_root)),
        _ => Err(ApiError::bad_request(
            "teams need a configured project; none is active",
        )),
    }
}

pub(super) fn provider_ids() -> Vec<String> {
    agents::registry()
        .into_iter()
        .filter(|manifest| manifest.kind == PluginKind::Agent)
        .map(|manifest| manifest.id)
        .collect()
}

pub(super) async fn get(State(state): State<AppState>) -> Result<Json<TeamsDocument>, ApiError> {
    let root = workspace_root(&state).await?;
    let path = fluid_index::teams_path(&root).display().to_string();
    let mut teams = tokio::task::spawn_blocking(move || fluid_index::load_teams(&root))
        .await
        .map_err(|error| ApiError::internal(format!("teams read stopped: {error}")))??;
    teams.normalize();
    let known = provider_ids();
    teams.validate(&known).map_err(|error| {
        ApiError::internal(format!(
            "`{path}` is not a valid teams file: {error}; known providers: {}",
            known.join(", ")
        ))
    })?;
    Ok(Json(teams))
}

pub(super) async fn put(
    State(state): State<AppState>,
    Json(mut teams): Json<TeamsDocument>,
) -> Result<Json<TeamsDocument>, ApiError> {
    let root = workspace_root(&state).await?;
    teams.normalize();
    let known = provider_ids();
    teams.validate(&known).map_err(|error| {
        ApiError::unprocessable(format!("{error}; known providers: {}", known.join(", ")))
    })?;
    let saved = teams.clone();
    tokio::task::spawn_blocking(move || fluid_index::save_teams(&root, &saved))
        .await
        .map_err(|error| ApiError::internal(format!("teams write stopped: {error}")))??;
    Ok(Json(teams))
}
