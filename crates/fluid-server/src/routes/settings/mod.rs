//! HTTP surface for the General/Project settings split.
//!
//! `/settings/general` is machine-level LLM configuration; `/settings/project` is a read-only view
//! of the active local project. Neither route runs an LLM or edits a repository.

use axum::{Json, Router, extract::State, routing::get};

mod project;
#[cfg(test)]
mod tests;

use project::project_get;

use crate::{
    AppState,
    error::ApiError,
    settings::{
        self, GeneralSettingsPatch, GeneralSettingsView, ModelCatalog, PROVIDERS, claude_models,
        ollama, opencode, proposed_model,
    },
};

pub(crate) fn api() -> Router<AppState> {
    Router::new()
        .route("/general", get(general_get).patch(general_patch))
        .route("/project", get(project_get))
}

pub(crate) async fn general_get(State(state): State<AppState>) -> Json<GeneralSettingsView> {
    let settings = settings::read(&state.inner.settings_path);
    let catalog = installed_catalog(&state).await;
    Json(settings::view(
        &settings,
        std::env::var_os("PATH").as_deref(),
        &catalog,
    ))
}

pub(crate) async fn general_patch(
    State(state): State<AppState>,
    Json(patch): Json<GeneralSettingsPatch>,
) -> Result<Json<GeneralSettingsView>, ApiError> {
    let path = &state.inner.settings_path;
    let catalog = installed_catalog(&state).await;
    let _guard = state.inner.settings_write.lock().await;
    let mut config = settings::read(path);
    settings::apply_patch(&mut config, &patch).map_err(ApiError::bad_request)?;
    remember_first_model(&mut config, &catalog);
    settings::write(path, &config).map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(Json(settings::view(
        &config,
        std::env::var_os("PATH").as_deref(),
        &catalog,
    )))
}

/// A runtime that is stopped or unreachable simply reports no models; settings still load.
async fn installed_catalog(state: &AppState) -> ModelCatalog {
    let mut catalog = ModelCatalog::new();
    match ollama::installed_models(&state.inner.ollama_base_url).await {
        Ok(models) => {
            catalog.insert("ollama".to_string(), models);
        }
        Err(error) => tracing::warn!("{error}"),
    }
    match opencode::installed_models().await {
        Ok(models) => {
            catalog.insert("opencode".to_string(), models);
        }
        Err(error) => tracing::warn!("{error}"),
    }
    catalog.insert("claude".to_string(), claude_models());
    catalog
}

/// Saving a selection with no explicit command remembers the first installed model, so the agent
/// never falls back to a guessed model name. An existing override wins.
fn remember_first_model(settings: &mut settings::GeneralSettings, catalog: &ModelCatalog) {
    for provider in PROVIDERS {
        if settings.selected.as_deref() != Some(provider.id)
            || settings.commands.contains_key(provider.id)
        {
            continue;
        }
        if let (Some(model), Some(template)) =
            (proposed_model(&provider, catalog), provider.model_command)
        {
            settings
                .commands
                .insert(provider.id.to_string(), template.replace("{model}", model));
        }
    }
}
