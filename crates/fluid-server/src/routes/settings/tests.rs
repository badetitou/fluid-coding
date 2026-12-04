use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{
    routes::test_support::{app, write_on},
    settings::model::{ChangesViewMode, DetectionSource, RailPosition},
};

// Shared with the zod tests. The manifest is the source of truth; the view is its wire projection.
const PROJECT_MANIFEST_FIXTURE: &str =
    include_str!("../../../../../fixtures/contracts/project.json");
const PROJECT_VIEW_FIXTURE: &str =
    include_str!("../../../../../fixtures/contracts/settings-project.json");

async fn get_json(app: &Router, uri: &str) -> Value {
    let response = app
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).expect("request"))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1_000_000)
        .await
        .expect("body");
    serde_json::from_slice(&bytes).expect("json")
}

#[tokio::test]
async fn general_view_lists_all_five_providers() {
    let value = get_json(&app(), "/api/settings/general").await;
    let view: super::GeneralSettingsView = serde_json::from_value(value).expect("view");
    assert_eq!(view.version, 1);
    assert_eq!(
        view.providers
            .iter()
            .map(|provider| provider.id.as_str())
            .collect::<Vec<_>>(),
        ["opencode", "codex", "claude", "copilot", "dsh"]
    );
    assert!(
        view.providers
            .iter()
            .all(|provider| provider.source == DetectionSource::Default
                || provider.source == DetectionSource::Override)
    );
    assert_eq!(view.effective_command, "claude-agent-acp");
    assert_eq!(view.rail_position, RailPosition::Left);
    assert_eq!(view.changes_view_mode, ChangesViewMode::List);
}

#[tokio::test]
async fn general_patch_persists_to_the_resolved_settings_path() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let workspace = std::env::temp_dir().join(format!(
        "fluid-settings-route-{nanos}-{}",
        std::process::id()
    ));
    let state = crate::AppState::try_new_in(workspace.clone()).expect("state");
    let path = state.inner.settings_path.clone();
    assert_eq!(
        path,
        workspace.join(".fluid-home/.fluid-coding/general-settings.json")
    );
    let router = Router::new().nest("/api", crate::routes::api(state));
    let (status, value) = write_on(
        &router,
        Method::PATCH,
        "/api/settings/general",
        json!({
            "theme": "badetitou-light",
            "railPosition": "right",
            "changesViewMode": "tree"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["theme"], "badetitou-light");
    assert_eq!(value["railPosition"], "right");
    assert_eq!(value["changesViewMode"], "tree");
    let stored = std::fs::read_to_string(&path).expect("settings file");
    assert!(stored.contains("badetitou-light"));
    assert!(stored.contains("\"changesViewMode\": \"tree\""));
    assert!(!stored.contains("tmp"), "atomic write leaves no temp file");
    let reloaded = get_json(&router, "/api/settings/general").await;
    assert_eq!(reloaded["theme"], "badetitou-light");
    assert_eq!(reloaded["changesViewMode"], "tree");
    let _ = std::fs::remove_dir_all(workspace);
}

#[tokio::test]
async fn the_agent_picker_omits_the_test_double_and_the_patch_refuses_it() {
    let workspace = std::env::temp_dir().join(format!("fluid-picker-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&workspace);
    let state = crate::AppState::try_new_in(workspace.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));
    let view = get_json(&router, "/api/settings/general").await;
    let ids: Vec<&str> = view["agents"]
        .as_array()
        .expect("agents")
        .iter()
        .filter_map(|agent| agent["id"].as_str())
        .collect();
    assert_eq!(ids, ["opencode", "claude-code", "codex"]);
    let (status, body) = write_on(
        &router,
        Method::PATCH,
        "/api/settings/general",
        json!({ "defaultAgent": "fake" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (status, saved) = write_on(
        &router,
        Method::PATCH,
        "/api/settings/general",
        json!({ "defaultAgent": "codex" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["defaultAgent"], "codex");
    let _ = std::fs::remove_dir_all(workspace);
}

#[tokio::test]
async fn concurrent_general_patches_do_not_lose_each_other() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let workspace = std::env::temp_dir().join(format!(
        "fluid-settings-parallel-{nanos}-{}",
        std::process::id()
    ));
    let state = crate::AppState::try_new_in(workspace.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));
    let (first, second) = tokio::join!(
        write_on(
            &router,
            Method::PATCH,
            "/api/settings/general",
            json!({ "changesViewMode": "tree" }),
        ),
        write_on(
            &router,
            Method::PATCH,
            "/api/settings/general",
            json!({ "railPosition": "right" }),
        ),
    );
    assert_eq!(first.0, StatusCode::OK);
    assert_eq!(second.0, StatusCode::OK);
    let reloaded = get_json(&router, "/api/settings/general").await;
    assert_eq!(reloaded["changesViewMode"], "tree");
    assert_eq!(reloaded["railPosition"], "right");
    let _ = std::fs::remove_dir_all(workspace);
}

#[tokio::test]
async fn project_view_parses_without_a_configured_project() {
    let value = get_json(&app(), "/api/settings/project").await;
    let view: super::project::ProjectSettingsView = serde_json::from_value(value).expect("view");
    assert!(!view.configured);
    assert_eq!(view.id, None);
    assert!(!view.root.is_empty(), "root is a path");
    assert!(view.repos.is_empty());
    assert_eq!(view.default_trust, super::project::TrustView::Task);
    assert!(view.plugins.is_empty());
    assert!(view.task_providers.is_empty());
    assert!(matches!(
        view.data_source,
        super::project::DataSourceView::Demo
    ));
    assert!(view.tags.is_empty());
}

#[test]
fn project_view_fixture_matches_rust_wire() {
    let expected: Value = serde_json::from_str(PROJECT_VIEW_FIXTURE).expect("fixture json");
    let view: super::project::ProjectSettingsView =
        serde_json::from_value(expected.clone()).expect("view");
    assert_eq!(view.tags, vec!["core", "frontend"]);
    assert_eq!(serde_json::to_value(view).expect("serialise"), expected);
}

#[tokio::test]
async fn project_view_exposes_tags_from_the_active_manifest() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let workspace = std::env::temp_dir().join(format!(
        "fluid-settings-project-{nanos}-{}",
        std::process::id()
    ));
    let config = workspace.join(".fluid-coding");
    std::fs::create_dir_all(&config).expect("config dir");
    std::fs::write(config.join("project.json"), PROJECT_MANIFEST_FIXTURE).expect("manifest");

    let state = crate::AppState::try_new_in(workspace.clone()).expect("state");
    let router = Router::new().nest("/api", crate::routes::api(state));
    let view: super::project::ProjectSettingsView =
        serde_json::from_value(get_json(&router, "/api/settings/project").await).expect("view");

    assert!(view.configured);
    assert_eq!(view.id.as_deref(), Some("atlas"));
    assert_eq!(view.default_trust, super::project::TrustView::Ask);
    assert_eq!(view.plugins, vec!["typescript-native", "rust-native"]);
    assert_eq!(view.tags, vec!["core", "frontend"]);
    assert_eq!(view.task_providers, vec!["local", "github"]);
    let _ = std::fs::remove_dir_all(workspace);
}

#[tokio::test]
async fn general_view_offers_the_known_claude_models_next_to_default() {
    let value = get_json(&app(), "/api/settings/general").await;
    let view: super::GeneralSettingsView = serde_json::from_value(value).expect("view");
    let claude = view
        .providers
        .iter()
        .find(|provider| provider.id == "claude")
        .expect("claude provider");
    assert_eq!(claude.models, ["opus", "sonnet", "haiku"]);
    assert!(
        !claude.models_installed,
        "known aliases are not installed models"
    );
    assert!(claude.takes_model);
    assert_eq!(claude.command, "claude-agent-acp");
    assert_eq!(
        claude.install_hint.as_deref(),
        Some("npm i -g @agentclientprotocol/claude-agent-acp")
    );
    assert_eq!(claude.source, DetectionSource::Default);
}
