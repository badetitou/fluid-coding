//! Plugin marketplace routes: the catalog view, and install, enable and disable per plugin. Every
//! refusal is a typed `MarketplaceError` turned into an `ApiError` with its wire `code`.

use axum::{
    Json,
    extract::{Path, State},
};
use std::{path::PathBuf, sync::Arc};

use fluid_core::{
    ForgePort, MarketplaceError, MarketplaceErrorCode, MarketplacePlugin, MarketplaceView,
    PluginRefusal, PluginRegistry, PluginRegistryView, PluginToggle, ReviewTabPluginFile,
};

use super::review_tabs::project_root;
use crate::{AppState, error::ApiError, marketplace, plugin_registry};

/// The installed manifests of a project, minus the plugins the user switched off (those are not
/// read at all). Unreadable settings are logged and every plugin is read as if enabled.
pub(super) async fn installed_files(root: PathBuf) -> Result<Vec<ReviewTabPluginFile>, ApiError> {
    tokio::task::spawn_blocking(move || {
        let disabled = match fluid_index::read_plugin_settings(&root) {
            Ok(settings) => settings.disabled,
            Err(error) => {
                tracing::warn!("plugin settings not applied: {}", error.message);
                Default::default()
            }
        };
        fluid_index::read_review_tab_plugins_except(&root, &disabled)
    })
    .await
    .map_err(|error| ApiError::internal(format!("plugin discovery stopped: {error}")))
}

/// The kernel registry for the active project: built-ins plus its installed manifests. This is the
/// one place routes look plugins up. Refusals are logged here and returned for the listing.
pub(super) async fn load(
    state: &AppState,
) -> Result<(PluginRegistry, Vec<PluginRefusal>), ApiError> {
    let files = match project_root(state).await {
        Some(root) => installed_files(root).await?,
        None => Vec::new(),
    };
    let forge: Arc<dyn ForgePort> = state.inner.forge.clone();
    let (registry, refused) = plugin_registry::build(Some(forge), &files);
    for refusal in &refused {
        tracing::warn!(path = %refusal.path, code = ?refusal.code, "plugin refused: {}", refusal.message);
    }
    Ok((registry, refused))
}

/// `GET /api/plugins`: the six ports and what is registered on each.
pub(super) async fn list(
    State(state): State<AppState>,
) -> Result<Json<PluginRegistryView>, ApiError> {
    let (registry, refused) = load(&state).await?;
    Ok(Json(registry.view(refused)))
}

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

#[cfg(test)]
mod tests {
    use std::fs;

    use axum::http::StatusCode;

    use crate::{AppState, routes::test_support::get_on};

    fn project(name: &str) -> std::path::PathBuf {
        let root =
            std::env::temp_dir().join(format!("fluid-registry-{name}-{}", std::process::id()));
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
    async fn lists_six_ports_with_builtins_bound_and_installed_manifests_unbound() {
        let root = project("listing");
        plugin(
            &root,
            "lint",
            r#"{"id":"lint","label":"Lint","kind":"analysis","version":"1.0.0","runtime":"wasm"}"#,
        );
        plugin(
            &root,
            "bad",
            r#"{"id":"bad","label":"Bad","kind":"agent","version":"1.0.0","runtime":"web"}"#,
        );
        let app = crate::app(AppState::try_new_in(root.clone()).expect("state"));
        let (status, body) = get_on(&app, "/api/plugins").await;
        assert_eq!(status, StatusCode::OK);
        let ports = body["ports"].as_array().expect("ports");
        let kinds: Vec<&str> = ports.iter().filter_map(|p| p["kind"].as_str()).collect();
        assert_eq!(
            kinds,
            ["workspace", "analysis", "view", "agent", "forge", "tools"]
        );
        let agents = ports[3]["plugins"].as_array().expect("agents");
        assert!(
            agents
                .iter()
                .all(|a| a["bound"] == true && a["source"] == "builtin")
        );
        assert!(agents.iter().any(|a| a["manifest"]["id"] == "fake"));
        let forges = ports[4]["plugins"].as_array().expect("forges");
        assert!(forges.iter().all(|f| f["bound"] == true));
        let analyses = ports[1]["plugins"].as_array().expect("analyses");
        let lint = analyses
            .iter()
            .find(|a| a["manifest"]["id"] == "lint")
            .expect("lint");
        assert_eq!(
            (lint["bound"].clone(), lint["source"].clone()),
            (false.into(), "installed".into())
        );
        assert_eq!(body["refused"][0]["code"], "runtimeNotAccepted");
        assert_eq!(body["refused"][0]["path"], ".fluid/plugins/bad/plugin.json");
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn the_agent_listing_reads_the_registry_and_offers_only_bound_agents() {
        let root = project("agents");
        plugin(
            &root,
            "extra",
            r#"{"id":"extra-agent","label":"Extra","kind":"agent","version":"1.0.0","runtime":"process","entry":"extra"}"#,
        );
        let app = crate::app(AppState::try_new_in(root.clone()).expect("state"));
        let (status, body) = get_on(&app, "/api/agents/plugins").await;
        assert_eq!(status, StatusCode::OK);
        let ids: Vec<&str> = body
            .as_array()
            .expect("agents")
            .iter()
            .filter_map(|a| a["id"].as_str())
            .collect();
        assert_eq!(ids, ["fluid", "fake", "opencode", "claude-code"]);
        let _ = fs::remove_dir_all(root);
    }
}
