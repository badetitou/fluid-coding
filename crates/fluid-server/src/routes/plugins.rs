//! Plugin marketplace routes: the catalog view, and install, enable and disable per plugin. Every
//! refusal is a typed `MarketplaceError` turned into an `ApiError` with its wire `code`.

use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{
    MarketplaceError, MarketplaceErrorCode, MarketplacePlugin, MarketplaceView, PluginToggle,
};

use super::review_tabs::project_root;
use crate::{AppState, error::ApiError, marketplace};

async fn active_root(state: &AppState) -> Result<std::path::PathBuf, ApiError> {
    project_root(state).await.ok_or_else(|| {
        MarketplaceError::new(
            MarketplaceErrorCode::NotConfigured,
            "open a project before using plugins",
        )
        .into()
    })
}

/// `GET /api/plugins/marketplace`.
pub(super) async fn view(State(state): State<AppState>) -> Result<Json<MarketplaceView>, ApiError> {
    let root = active_root(&state).await?;
    Ok(Json(marketplace::view(root).await?))
}

/// `POST /api/plugins/{id}/install`.
pub(super) async fn install(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<MarketplacePlugin>, ApiError> {
    let root = active_root(&state).await?;
    Ok(Json(marketplace::install(root, id).await?))
}

/// `POST /api/plugins/{id}/enable`.
pub(super) async fn enable(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<PluginToggle>, ApiError> {
    set_enabled(&state, id, true).await
}

/// `POST /api/plugins/{id}/disable`.
pub(super) async fn disable(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<PluginToggle>, ApiError> {
    set_enabled(&state, id, false).await
}

async fn set_enabled(
    state: &AppState,
    id: String,
    enabled: bool,
) -> Result<Json<PluginToggle>, ApiError> {
    let root = active_root(state).await?;
    Ok(Json(marketplace::set_enabled(root, id, enabled).await?))
}
