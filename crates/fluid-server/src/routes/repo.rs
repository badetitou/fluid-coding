//! The repo the shell is looking at: name, root, current branch and distance from the base.

use axum::{Json, extract::State};
use serde::Serialize;

use crate::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RepoView {
    name: Option<String>,
    root: Option<String>,
    branch: Option<String>,
    ahead: Option<u32>,
    base: String,
}

pub(crate) async fn get(State(state): State<AppState>) -> Json<RepoView> {
    let base = state.inner.impact.base.clone();
    let registry = state.inner.projects.read().await;
    if !registry.is_configured() {
        return Json(RepoView {
            name: None,
            root: None,
            branch: None,
            ahead: None,
            base,
        });
    }
    let Some(project) = registry.active() else {
        return Json(RepoView {
            name: None,
            root: None,
            branch: None,
            ahead: None,
            base,
        });
    };
    let mut warnings = Vec::new();
    let current = fluid_index::current_branch(&project, &base, &mut warnings);
    for warning in warnings {
        tracing::warn!(%warning, "repo: branch unavailable");
    }
    let root = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .map(|repo| {
            // `components()` drops the `.` of a single-repo project, so the root reads cleanly.
            std::path::Path::new(&project.workspace_root)
                .join(&repo.path)
                .components()
                .collect::<std::path::PathBuf>()
                .to_string_lossy()
                .into_owned()
        });
    Json(RepoView {
        name: Some(project.name.clone()),
        root,
        branch: current.branch,
        ahead: current.ahead,
        base,
    })
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn reports_the_base_even_when_no_project_is_configured() {
        let (status, body) = get("/api/repo").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["base"], "main");
        assert!(body["branch"].is_null());
    }
}
