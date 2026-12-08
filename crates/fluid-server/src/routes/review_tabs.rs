//! `GET /api/review/tabs`: the review bar. It is the registry's View plugins of slot `review.tab`
//! (ADR-0064 R4e): the built-ins and the manifests installed in the active project. A View bound to
//! an unknown or unbound analysis is listed unbound with the reason; a refused manifest is in
//! `errors`, and the other tabs still load.

use std::path::PathBuf;

use axum::{Json, extract::State};
use fluid_core::ReviewTabsView;

use crate::AppState;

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

pub(super) async fn list(State(state): State<AppState>) -> Json<ReviewTabsView> {
    let plugins = state.plugins().await;
    Json(plugins.registry.review_tabs(plugins.refused.clone()))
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

    fn view(id: &str, binding: &str) -> String {
        format!(
            r#"{{"id":"{id}","label":"{id}","kind":"view","version":"1.0.0","runtime":"web","host":"web","slots":["review.tab"],"config":{{"binding":{binding}}}}}"#
        )
    }

    async fn tabs(root: &std::path::Path) -> serde_json::Value {
        let app = crate::app(AppState::try_new_in(root.to_path_buf()).expect("state"));
        let (status, body) = get_on(&app, "/api/review/tabs").await;
        assert_eq!(status, StatusCode::OK);
        body
    }

    fn ids(body: &serde_json::Value) -> Vec<&str> {
        body["tabs"]
            .as_array()
            .expect("tabs")
            .iter()
            .filter_map(|tab| tab["id"].as_str())
            .collect()
    }

    #[tokio::test]
    async fn lists_builtins_then_installed_views_and_reports_invalid_ones() {
        let root = project("discover");
        plugin(
            &root,
            "core",
            r#"{"id":"core-structure","version":"1.0.0","title":"Core","kind":"session-analysis","capabilities":["sessions:read"]}"#,
        );
        plugin(&root, "broken", r#"{"id":"broken","version":"1.0.0""#);
        let body = tabs(&root).await;
        assert_eq!(
            ids(&body),
            [
                "changes",
                "analysis",
                "structure-matrix",
                "structure-graph",
                "change-shape-groups",
                "linked-tests-report",
                "blast-radius-annotations",
                "ai-review-findings",
                "core-structure"
            ]
        );
        assert_eq!(body["tabs"][1]["renderer"], "session-analysis");
        assert_eq!(body["tabs"][1]["binding"]["source"], "sessions");
        assert_eq!(body["tabs"][8]["source"], "installed");
        assert_eq!(body["tabs"][8]["bound"], true);
        assert_eq!(
            body["errors"][0]["path"],
            ".fluid/plugins/broken/plugin.json"
        );
        assert_eq!(body["errors"][0]["code"], "invalidJson");
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn a_view_bound_to_a_known_result_is_a_tab_with_that_renderer() {
        let root = project("bound");
        let binding = r#"{"analysis":"structure","result":"graph"}"#;
        plugin(&root, "mine", &view("my-graph", binding));
        let body = tabs(&root).await;
        let tab = &body["tabs"][8];
        assert_eq!(tab["id"], "my-graph");
        assert_eq!(tab["bound"], true);
        assert_eq!(tab["renderer"], "structure-graph");
        assert_eq!(tab["binding"]["result"], "graph");
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn a_view_bound_to_an_unknown_analysis_is_listed_unbound_with_a_reason() {
        let root = project("unbound");
        plugin(
            &root,
            "nope",
            &view("nope-view", r#"{"analysis":"nope","result":"x"}"#),
        );
        plugin(
            &root,
            "model",
            &view("model-view", r#"{"analysis":"model","result":"status"}"#),
        );
        let body = tabs(&root).await;
        assert_eq!(body["tabs"].as_array().map(Vec::len), Some(10));
        let by_id = |id: &str| {
            body["tabs"]
                .as_array()
                .and_then(|tabs| tabs.iter().find(|tab| tab["id"] == id))
                .expect(id)
        };
        let nope = by_id("nope-view");
        assert_eq!(nope["bound"], false);
        assert!(nope.get("renderer").is_none());
        assert_eq!(nope["unboundReason"], "analysis `nope` is not registered");
        let model = by_id("model-view");
        assert_eq!(model["bound"], false);
        assert_eq!(model["unboundReason"], "no renderer draws `model.status`");
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn errors_carry_refusals_of_any_port() {
        let root = project("refusals");
        // An analysis manifest that reuses a built-in id is refused, whatever its port.
        plugin(
            &root,
            "dup",
            r#"{"id":"structure","label":"Dup","kind":"analysis","version":"1.0.0","runtime":"wasm"}"#,
        );
        let body = tabs(&root).await;
        assert_eq!(body["tabs"].as_array().map(Vec::len), Some(8));
        assert_eq!(body["errors"][0]["path"], ".fluid/plugins/dup/plugin.json");
        assert_eq!(body["errors"][0]["code"], "duplicateId");
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn a_project_without_plugins_gets_the_eight_builtin_tabs() {
        let root = project("none");
        let body = tabs(&root).await;
        assert_eq!(body["tabs"].as_array().map(Vec::len), Some(8));
        assert!(
            body["tabs"]
                .as_array()
                .expect("tabs")
                .iter()
                .all(|tab| tab["bound"] == true && tab["source"] == "builtin")
        );
        assert_eq!(body["errors"], serde_json::json!([]));
        let _ = fs::remove_dir_all(root);
    }
}
