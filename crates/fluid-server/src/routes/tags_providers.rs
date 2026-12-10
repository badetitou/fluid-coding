//! `/api/tags/providers` (ADR-0070): which Analysis plugins provide tags, switching one on or off, and
//! asking one to recompute. A provider that fails keeps its last tags and reports `failed`.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{TagProviderSetting, TagProviderState, TagProviderStatus, TagProviderUpdate};

use crate::{
    AppState,
    error::ApiError,
    tags::{self, Refusal},
};

async fn known(state: &AppState, id: &str) -> Result<(), ApiError> {
    if tags::provider_ids(state).await.iter().any(|(p, _)| p == id) {
        Ok(())
    } else {
        Err(ApiError::not_found(format!("`{id}` does not provide tags")))
    }
}

fn unwrap_refusal(refusal: Refusal) -> ApiError {
    match refusal {
        Refusal::Api(error) => error,
        Refusal::Invalid(errors) => ApiError::unprocessable(errors.first().map_or_else(
            || "invalid tag definitions".to_string(),
            |e| e.message.clone(),
        )),
    }
}

/// `GET /api/tags/providers`.
pub(crate) async fn list(
    State(state): State<AppState>,
) -> Result<Json<Vec<TagProviderStatus>>, ApiError> {
    let root = tags::project_root(&state).await?;
    let defs = tags::read_defs(&root).await?;
    Ok(Json(tags::statuses(&state, &root, &defs).await))
}

/// `PUT /api/tags/providers/{id}`: enable or disable. Enabling a provider that never ran computes it.
pub(crate) async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(update): Json<TagProviderUpdate>,
) -> Result<Json<TagProviderStatus>, ApiError> {
    known(&state, &id).await?;
    let root = tags::project_root(&state).await?;
    let defs = tags::mutate_defs(&root, |defs| {
        defs.providers.retain(|p| p.id != id);
        defs.providers.push(TagProviderSetting {
            id: id.clone(),
            enabled: update.enabled,
        });
        Ok(())
    })
    .await
    .map_err(unwrap_refusal)?;
    let status = tags::statuses(&state, &root, &defs)
        .await
        .into_iter()
        .find(|s| s.id == id);
    match status {
        Some(status) if update.enabled && status.state == TagProviderState::Idle => {
            Ok(Json(tags::recompute(&state, &root, &id, &defs).await?))
        }
        Some(status) => Ok(Json(status)),
        None => Err(ApiError::not_found(format!("`{id}` does not provide tags"))),
    }
}

/// `POST /api/tags/providers/{id}/recompute`.
pub(crate) async fn recompute(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<TagProviderStatus>, ApiError> {
    known(&state, &id).await?;
    let root = tags::project_root(&state).await?;
    let defs = tags::read_defs(&root).await?;
    if !defs.provider_enabled(&id) {
        return Err(ApiError::conflict(format!("provider `{id}` is disabled"))
            .with_code("provider_disabled"));
    }
    Ok(Json(tags::recompute(&state, &root, &id, &defs).await?))
}
