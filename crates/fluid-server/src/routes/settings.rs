//! HTTP surface for the General/Project settings split.
//!
//! `/settings/general` is machine-level LLM configuration; `/settings/project` is a read-only view
//! of the active local project. Neither route runs an LLM or edits a repository.

use std::path::PathBuf;

use axum::{Json, Router, extract::State, routing::get};
use fluid_core::ProjectTrust;
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    error::ApiError,
    settings::{self, GeneralSettingsPatch, GeneralSettingsView, ModelCatalog, PROVIDERS, ollama},
};

pub(crate) fn api() -> Router<AppState> {
    Router::new()
        .route("/general", get(general_get).patch(general_patch))
        .route("/project", get(project_get))
}

pub(crate) async fn general_get(State(state): State<AppState>) -> Json<GeneralSettingsView> {
    let settings = settings::read(&state.inner.settings_path);
    let catalog = installed_catalog(&state).await;
    Json(settings::view(
        &settings,
        std::env::var_os("PATH").as_deref(),
        &catalog,
    ))
}

pub(crate) async fn general_patch(
    State(state): State<AppState>,
    Json(patch): Json<GeneralSettingsPatch>,
) -> Result<Json<GeneralSettingsView>, ApiError> {
    let path = &state.inner.settings_path;
    let catalog = installed_catalog(&state).await;
    let mut config = settings::read(path);
    settings::apply_patch(&mut config, &patch).map_err(ApiError::bad_request)?;
    remember_first_model(&mut config, &catalog);
    settings::write(path, &config).map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(Json(settings::view(
        &config,
        std::env::var_os("PATH").as_deref(),
        &catalog,
    )))
}

/// A runtime that is stopped or unreachable simply reports no models; settings still load.
async fn installed_catalog(state: &AppState) -> ModelCatalog {
    match ollama::installed_models(&state.inner.ollama_base_url).await {
        Ok(models) => ModelCatalog::from([("ollama".to_string(), models)]),
        Err(error) => {
            tracing::warn!("{error}");
            ModelCatalog::new()
        }
    }
}

/// Saving a selection with no explicit command remembers the first installed model, so the agent
/// never falls back to a guessed model name. An existing override wins.
fn remember_first_model(settings: &mut settings::GeneralSettings, catalog: &ModelCatalog) {
    for provider in PROVIDERS {
        if settings.selected.as_deref() != Some(provider.id)
            || settings.commands.contains_key(provider.id)
        {
            continue;
        }
        if let (Some(model), Some(template)) = (
            catalog.get(provider.id).and_then(|models| models.first()),
            provider.model_command,
        ) {
            settings
                .commands
                .insert(provider.id.to_string(), template.replace("{model}", model));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum TrustView {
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
enum DataSourceView {
    Real,
    Demo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectRepoView {
    key: String,
    path: String,
    languages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectSettingsView {
    configured: bool,
    id: Option<String>,
    name: String,
    root: String,
    repos: Vec<ProjectRepoView>,
    default_trust: TrustView,
    plugins: Vec<String>,
    task_providers: Vec<String>,
    data_source: DataSourceView,
    warnings: Vec<String>,
}

async fn project_get(State(state): State<AppState>) -> Json<ProjectSettingsView> {
    let registry = state.inner.projects.read().await;
    let project = registry
        .is_configured()
        .then(|| registry.active())
        .flatten();
    let (id, name, root, repos, default_trust, plugins, task_providers) = match project {
        Some(project) => (
            Some(project.id),
            project.name,
            project.workspace_root,
            project
                .repos
                .into_iter()
                .map(|repo| ProjectRepoView {
                    key: repo.key,
                    path: repo.path,
                    languages: repo.languages,
                })
                .collect(),
            TrustView::from(project.settings.default_trust),
            project.settings.plugins,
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
        ),
    };
    let data_source = if state.inner.data_source == "real" {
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
        task_providers,
        data_source,
        warnings: state.inner.warnings.clone(),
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

#[cfg(test)]
mod tests {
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
        let view: super::ProjectSettingsView = serde_json::from_value(value).expect("view");
        assert!(!view.configured);
        assert_eq!(view.id, None);
        assert!(!view.root.is_empty(), "root is a path");
        assert!(view.repos.is_empty());
        assert_eq!(view.default_trust, super::TrustView::Propose);
        assert!(view.plugins.is_empty());
        assert!(view.task_providers.is_empty());
        assert!(matches!(view.data_source, super::DataSourceView::Demo));
    }
}
