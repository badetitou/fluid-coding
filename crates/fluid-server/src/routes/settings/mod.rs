//! HTTP surface for the General/Project settings split.
//!
//! `/settings/general` is machine-level LLM configuration; `/settings/project` is a read-only view
//! of the active local project. Neither route runs an LLM or edits a repository.

use axum::{Json, Router, extract::State, routing::get};
use fluid_core::{PluginKind, PluginRuntime};

mod project;
#[cfg(test)]
mod tests;

use project::project_get;

use crate::{
    AppState,
    error::ApiError,
    process_path::child_path,
    settings::{
        self, AgentChoice, GeneralSettingsPatch, GeneralSettingsView, ModelCatalog, claude_models,
        model::agent_provider, opencode,
    },
};

pub(crate) fn api() -> Router<AppState> {
    Router::new()
        .route("/general", get(general_get).patch(general_patch))
        .route("/project", get(project_get))
}

pub(crate) async fn general_get(State(state): State<AppState>) -> Json<GeneralSettingsView> {
    let settings = settings::read(&state.inner.settings_path);
    let catalog = installed_catalog().await;
    let mut view = settings::view(&settings, child_path().as_deref(), &catalog);
    view.agents = agent_choices(&state).await;
    Json(view)
}

/// The agents the registry can run, for the default-agent picker.
async fn agent_choices(state: &AppState) -> Vec<AgentChoice> {
    let plugins = state.plugins().await;
    let registry = &plugins.registry;
    registry
        .manifests(PluginKind::Agent)
        // The native test double is listed by the registry but is not a choice for users.
        .filter(|manifest| {
            registry.is_bound(&manifest.id) && manifest.runtime == PluginRuntime::Process
        })
        .map(|manifest| AgentChoice {
            id: manifest.id.clone(),
            label: manifest.label.clone(),
            provider: agent_provider(&manifest.id).map(str::to_string),
        })
        .collect()
}

pub(crate) async fn general_patch(
    State(state): State<AppState>,
    Json(patch): Json<GeneralSettingsPatch>,
) -> Result<Json<GeneralSettingsView>, ApiError> {
    let path = &state.inner.settings_path;
    let catalog = installed_catalog().await;
    let _guard = state.inner.settings_write.lock().await;
    let mut config = settings::read(path);
    settings::apply_patch(&mut config, &patch).map_err(ApiError::bad_request)?;
    settings::write(path, &config).map_err(|error| ApiError::internal(error.to_string()))?;
    let mut view = settings::view(&config, child_path().as_deref(), &catalog);
    view.agents = agent_choices(&state).await;
    Ok(Json(view))
}

/// A runtime that is stopped or unreachable simply reports no models; settings still load.
async fn installed_catalog() -> ModelCatalog {
    let mut catalog = ModelCatalog::new();
    match opencode::installed_models().await {
        Ok(models) => {
            catalog.insert("opencode".to_string(), models);
        }
        Err(error) => tracing::warn!("{error}"),
    }
    catalog.insert("claude".to_string(), claude_models());
    catalog
}
