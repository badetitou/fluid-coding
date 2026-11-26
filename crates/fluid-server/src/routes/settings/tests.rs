use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{
    routes::test_support::{app, write_on},
    settings::model::{DetectionSource, RailPosition},
};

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
        ["opencode", "codex", "claude", "copilot", "ollama"]
    );
    assert!(
        view.providers
            .iter()
            .all(|provider| provider.source == DetectionSource::Default
                || provider.source == DetectionSource::Override)
    );
    assert_eq!(view.effective_command, "claude -p");
    assert_eq!(view.rail_position, RailPosition::Left);
}

#[test]
fn saving_a_provider_with_models_remembers_the_first_installed_model() {
    let mut settings = crate::settings::GeneralSettings {
        selected: Some("ollama".into()),
        ..crate::settings::GeneralSettings::default()
    };
    let catalog = crate::settings::ModelCatalog::from([(
        "ollama".to_string(),
        vec!["llama3:latest".into(), "qwen2.5-coder:7b".into()],
    )]);
    super::remember_first_model(&mut settings, &catalog);
    assert_eq!(
        settings.commands.get("ollama").map(String::as_str),
        Some("ollama run llama3:latest")
    );

    // An explicit choice is the last remembered one and wins over the default.
    settings
        .commands
        .insert("ollama".into(), "ollama run qwen2.5-coder:7b".into());
    super::remember_first_model(&mut settings, &catalog);
    assert_eq!(
        settings.commands.get("ollama").map(String::as_str),
        Some("ollama run qwen2.5-coder:7b")
    );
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
        json!({ "theme": "badetitou-light", "railPosition": "right" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["theme"], "badetitou-light");
    assert_eq!(value["railPosition"], "right");
    let stored = std::fs::read_to_string(&path).expect("settings file");
    assert!(stored.contains("badetitou-light"));
    assert!(!stored.contains("tmp"), "atomic write leaves no temp file");
    let reloaded = get_json(&router, "/api/settings/general").await;
    assert_eq!(reloaded["theme"], "badetitou-light");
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
    assert_eq!(view.default_trust, super::project::TrustView::Propose);
    assert!(view.plugins.is_empty());
    assert!(view.task_providers.is_empty());
    assert!(matches!(
        view.data_source,
        super::project::DataSourceView::Demo
    ));
}
