//! Pointing the Model at the active project (ADR-0063 R2): on a switch, and when the server starts.

use std::path::PathBuf;

use fluid_core::Project;

use crate::{AppState, model_service::project_root};

/// Points the Model at the active project's checkout, or clears it in demo mode.
pub(crate) async fn follow_project(state: &AppState, project: &Project, demo_mode: bool) {
    let settings_root = (!demo_mode).then(|| crate::plugin_registry::plugin_root(project));
    state.inner.structure.follow(settings_root).await;
    let workspace = if demo_mode {
        None
    } else {
        state.repository().await.ok()
    };
    state
        .inner
        .model
        .set_tags_root((!demo_mode).then(|| PathBuf::from(&project.workspace_root)));
    match workspace {
        Some(workspace) => {
            let root = project_root(project);
            state.inner.model.activate(root, workspace).await
        }
        None => state.inner.model.deactivate().await,
    }
}

/// Server start: build the Model of the active project, if one is configured.
pub(crate) async fn start(state: &AppState) {
    let project = {
        let projects = state.inner.projects.read().await;
        projects
            .is_configured()
            .then(|| projects.active())
            .flatten()
    };
    match project {
        Some(project) => follow_project(state, &project, false).await,
        None => state.inner.model.deactivate().await,
    }
}
