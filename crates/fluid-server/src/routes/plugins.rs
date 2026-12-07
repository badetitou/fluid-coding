//! Plugin marketplace routes: the catalog view, and install, enable and disable per plugin. Every
//! refusal is a typed `MarketplaceError` turned into an `ApiError` with its wire `code`.

use axum::{
    Json,
    extract::{Path, State},
};

use fluid_core::{
    MarketplaceError, MarketplaceErrorCode, MarketplacePlugin, MarketplaceView, PerPluginSettings,
    PluginRegistryView, PluginToggle,
};

use super::review_tabs::project_root;
use crate::{AppState, error::ApiError, marketplace, plugin_registry};

/// `GET /api/plugins`: the six ports and what is registered on each, read from the registry kept in
/// app state.
pub(super) async fn list(State(state): State<AppState>) -> Json<PluginRegistryView> {
    let plugins = state.plugins().await;
    Json(plugins.registry.view(plugins.refused.clone()))
}

/// `GET /api/tool-servers`: the MCP servers a run in the active project will declare.
pub(super) async fn tool_servers(
    State(state): State<AppState>,
) -> Json<fluid_core::ToolServersView> {
    Json(crate::agents::tool_servers::view_for_active_project(&state).await)
}

/// Installing, enabling or disabling a plugin changes what the project has installed.
async fn reload(state: &AppState) {
    plugin_registry::reload_active(state).await;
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

/// `GET /api/plugins/settings`.
pub(super) async fn settings(
    State(state): State<AppState>,
) -> Result<Json<PerPluginSettings>, ApiError> {
    let root = active_root(&state).await?;
    Ok(Json(marketplace::plugin_settings(root).await?))
}

/// `PUT /api/plugins/settings`.
pub(super) async fn update_settings(
    State(state): State<AppState>,
    Json(settings): Json<PerPluginSettings>,
) -> Result<Json<PerPluginSettings>, ApiError> {
    let root = active_root(&state).await?;
    Ok(Json(
        marketplace::update_plugin_settings(root, settings).await?,
    ))
}

/// `POST /api/plugins/{id}/install`.
pub(super) async fn install(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<MarketplacePlugin>, ApiError> {
    let root = active_root(&state).await?;
    let installed = marketplace::install(root, id).await?;
    reload(&state).await;
    Ok(Json(installed))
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
    let toggle = marketplace::set_enabled(root, id, enabled).await?;
    reload(state).await;
    Ok(Json(toggle))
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
        let agent_ids: Vec<&str> = agents
            .iter()
            .filter_map(|a| a["manifest"]["id"].as_str())
            .collect();
        assert_eq!(agent_ids, ["fake", "opencode", "claude-code", "codex"]);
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
        assert_eq!(
            ids,
            ["fake", "opencode", "claude-code", "codex", "extra-agent"]
        );
        let (_, listing) = get_on(&app, "/api/plugins").await;
        let extra = listing["ports"][3]["plugins"]
            .as_array()
            .and_then(|agents| agents.iter().find(|a| a["manifest"]["id"] == "extra-agent"))
            .expect("extra agent listed")
            .clone();
        assert_eq!(
            (extra["bound"].clone(), extra["source"].clone()),
            (true.into(), "installed".into())
        );
        let _ = fs::remove_dir_all(root);
    }
}
