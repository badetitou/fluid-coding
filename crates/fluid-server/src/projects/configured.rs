//! The project the app is configured with, for the routes and the on-demand analyses that read it.

use fluid_core::Project;

use crate::{AppState, error::ApiError};

/// The active project, or a typed refusal when the app has no configured one.
pub(crate) async fn configured_project(state: &AppState) -> Result<Project, ApiError> {
    let registry = state.inner.projects.read().await;
    if !registry.is_configured() {
        return Err(ApiError::bad_request("no configured project to review"));
    }
    registry
        .active()
        .ok_or_else(|| ApiError::internal("configured project has no active entry"))
}
