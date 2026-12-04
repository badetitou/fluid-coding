//! `GET /api/review/tabs`: the review page's tabs. Built-in tabs come from `fluid-core`; project
//! plugins from the active project's `.fluid/plugins/<dir>/plugin.json`. An invalid plugin is
//! listed in `errors` and the other tabs still load.

use std::path::PathBuf;

use axum::{Json, extract::State};
use fluid_core::{ReviewTabCatalog, builtin_review_tabs};

use crate::{AppState, error::ApiError};

/// The active project's root, or `None` before setup: then only the built-in tabs show.
pub(super) async fn project_root(state: &AppState) -> Option<PathBuf> {
    let registry = state.inner.projects.read().await;
    match registry.active() {
        Some(project) if registry.is_configured() => {
            Some(crate::plugin_registry::plugin_root(&project))
        }
        _ => None,
    }
}

pub(super) async fn list(
    State(state): State<AppState>,
) -> Result<Json<ReviewTabCatalog>, ApiError> {
    let root = project_root(&state).await;
    let files = match root {
        Some(root) => super::plugins::installed_files(root).await?,
        None => Vec::new(),
    };
    let catalog = ReviewTabCatalog::build(&builtin_review_tabs(), files);
    for error in &catalog.errors {
        tracing::warn!(path = %error.path, code = ?error.code, "review-tab plugin refused: {}", error.message);
    }
    Ok(Json(catalog))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use axum::http::StatusCode;

    use crate::{AppState, routes::test_support::get_on};

    fn project(name: &str) -> std::path::PathBuf {
        let root =
            std::env::temp_dir().join(format!("fluid-review-tabs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".fluid-coding")).expect("config");
        fs::write(
            root.join(".fluid-coding/project.json"),
            r#"{"version":1,"id":"copy","name":"Copy","repos":[{"key":"app","path":"."}]}"#,
        )
        .expect("manifest");
        root
    }

    fn plugin(root: &std::path::Path, dir: &str, text: &str) {
        let dir = root.join(".fluid/plugins").join(dir);
        fs::create_dir_all(&dir).expect("plugin dir");
        fs::write(dir.join("plugin.json"), text).expect("plugin");
    }

    #[tokio::test]
    async fn lists_builtins_then_project_plugins_and_reports_invalid_ones() {
        let root = project("discover");
        plugin(
            &root,
            "core",
            r#"{"id":"core-structure","version":"1.0.0","title":"Core","kind":"session-analysis","capabilities":["sessions:read"]}"#,
        );
        plugin(&root, "broken", r#"{"id":"broken","version":"1.0.0""#);
        let app = crate::app(AppState::try_new_in(root.clone()).expect("state"));
        let (status, body) = get_on(&app, "/api/review/tabs").await;
        assert_eq!(status, StatusCode::OK);
        let ids: Vec<&str> = body["tabs"]
            .as_array()
            .expect("tabs")
            .iter()
            .filter_map(|tab| tab["id"].as_str())
            .collect();
        assert_eq!(
            ids,
            [
                "changes",
                "analysis",
                "structure",
                "graph",
                "core-structure"
            ]
        );
        assert_eq!(body["tabs"][1]["kind"], "session-analysis");
        assert_eq!(body["tabs"][4]["source"], "project");
        assert_eq!(
            body["errors"][0]["path"],
            ".fluid/plugins/broken/plugin.json"
        );
        assert_eq!(body["errors"][0]["code"], "invalidJson");
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn a_project_without_plugins_gets_the_builtin_tabs() {
        let root = project("none");
        let app = crate::app(AppState::try_new_in(root.clone()).expect("state"));
        let (status, body) = get_on(&app, "/api/review/tabs").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["tabs"].as_array().map(Vec::len), Some(4));
        assert_eq!(body["errors"], serde_json::json!([]));
        let _ = fs::remove_dir_all(root);
    }
}
