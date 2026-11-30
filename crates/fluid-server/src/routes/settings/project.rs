//! Read-only view of the active local project.

use std::path::PathBuf;

use axum::{Json, extract::State};
use fluid_core::ProjectTrust;
use serde::{Deserialize, Serialize};

use crate::AppState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum TrustView {
    Propose,
    Edit,
    Auto,
}

impl From<ProjectTrust> for TrustView {
    fn from(trust: ProjectTrust) -> Self {
        match trust {
            ProjectTrust::Propose => Self::Propose,
            ProjectTrust::Edit => Self::Edit,
            ProjectTrust::Auto => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum DataSourceView {
    Real,
    Demo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProjectRepoView {
    key: String,
    path: String,
    languages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProjectSettingsView {
    pub(super) configured: bool,
    pub(super) id: Option<String>,
    pub(super) name: String,
    pub(super) root: String,
    pub(super) repos: Vec<ProjectRepoView>,
    pub(super) default_trust: TrustView,
    pub(super) plugins: Vec<String>,
    // Older views may omit it; a PATCH replaces all settings, so tags must be visible here.
    #[serde(default)]
    pub(super) tags: Vec<String>,
    pub(super) task_providers: Vec<String>,
    pub(super) data_source: DataSourceView,
    pub(super) warnings: Vec<String>,
}

pub(super) async fn project_get(State(state): State<AppState>) -> Json<ProjectSettingsView> {
    let registry = state.inner.projects.read().await;
    let project = registry
        .is_configured()
        .then(|| registry.active())
        .flatten();
    let (id, name, root, repos, default_trust, plugins, tags, task_providers) = match project {
        Some(project) => (
            Some(project.id),
            project.name,
            project.workspace_root,
            project
                .repos
                .into_iter()
                .map(|repo| ProjectRepoView {
                    key: repo.key,
                    path: repo.path.unwrap_or_default(),
                    languages: repo.languages,
                })
                .collect(),
            TrustView::from(project.settings.default_trust),
            project.settings.plugins,
            project.settings.tags,
            project.settings.task_providers,
        ),
        None => (
            None,
            String::new(),
            fallback_root(),
            Vec::new(),
            TrustView::Propose,
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ),
    };
    let workspace = state.workspace().await;
    let data_source = if workspace.data_source == "real" {
        DataSourceView::Real
    } else {
        DataSourceView::Demo
    };
    Json(ProjectSettingsView {
        configured: id.is_some(),
        id,
        name,
        root,
        repos,
        default_trust,
        plugins,
        tags,
        task_providers,
        data_source,
        warnings: workspace.warnings.clone(),
    })
}

fn fallback_root() -> String {
    std::env::var_os("FLUID_WORKSPACE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
        .to_string_lossy()
        .into_owned()
}
