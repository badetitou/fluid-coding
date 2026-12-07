//! Marketplace routes against a real HTTP catalog served on 127.0.0.1: install, checksum and identity
//! refusals, typed errors, and enable/disable.

use std::{fs, path::PathBuf};

use axum::{
    Router,
    http::{Method, StatusCode},
    routing::get,
};
use fluid_core::sha256_hex;
use serde_json::{Value, json};

use crate::{
    AppState,
    routes::test_support::{get_on, write_on},
};

const GOOD: &str = r#"{"id":"core-structure","version":"1.2.0","title":"Core structure","kind":"session-analysis","capabilities":["sessions:read"]}"#;
const TAMPERED: &str = r#"{"id":"tampered","version":"1.0.0","title":"Tampered","kind":"session-analysis","capabilities":["sessions:read"]}"#;
const RENAMED: &str = r#"{"id":"other","version":"1.0.0","title":"Renamed","kind":"session-analysis","capabilities":["sessions:read"]}"#;

/// The catalog this server serves. Checksums are computed from the bytes it serves, so the only
/// failure a test provokes is the one it names: `tampered` promises the GOOD bytes, `renamed` is
/// checksummed correctly but declares another id.
fn catalog(base: &str) -> String {
    json!({
        "version": 1,
        "plugins": [
            {
                "id": "core-structure", "version": "1.2.0", "description": "Core structure tab.",
                "source": format!("{base}/plugins/core-structure/plugin.json"),
                "checksum": sha256_hex(GOOD.as_bytes())
            },
            {
                "id": "tampered", "version": "1.0.0", "description": "Bytes changed after publishing.",
                "source": format!("{base}/plugins/tampered/plugin.json"),
                "checksum": sha256_hex(GOOD.as_bytes())
            },
            {
                "id": "renamed", "version": "1.0.0", "description": "Declares another id.",
                "source": format!("{base}/plugins/renamed/plugin.json"),
                "checksum": sha256_hex(RENAMED.as_bytes())
            }
        ]
    })
    .to_string()
}

fn text_route(body: String) -> axum::routing::MethodRouter {
    get(move || {
        let body = body.clone();
        async move { body }
    })
}

/// Binds first so the catalog can name its own base URL, then serves it until the test ends.
async fn catalog_server() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let router = Router::new()
        .route("/catalog.json", text_route(catalog(&base)))
        .route("/broken.json", text_route("not json".into()))
        .route("/huge.json", text_route(" ".repeat(512 * 1024 + 1)))
        .route(
            "/plugins/core-structure/plugin.json",
            text_route(GOOD.into()),
        )
        .route("/plugins/tampered/plugin.json", text_route(TAMPERED.into()))
        .route("/plugins/renamed/plugin.json", text_route(RENAMED.into()));
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    base
}

/// A local URL nothing listens on: connecting is refused at once.
async fn dead_url() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    drop(listener);
    format!("{base}/catalog.json")
}

fn project(name: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("fluid-marketplace-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join(".fluid-coding")).expect("config");
    fs::write(
        root.join(".fluid-coding/project.json"),
        r#"{"version":1,"id":"copy","name":"Copy","repos":[{"key":"app","path":"."}]}"#,
    )
    .expect("manifest");
    root
}

fn set_catalog(root: &std::path::Path, url: Option<&str>) {
    fs::create_dir_all(root.join(".fluid")).expect("fluid dir");
    let settings = match url {
        Some(url) => json!({ "version": 1, "catalogUrl": url }),
        None => json!({ "version": 1 }),
    };
    fs::write(root.join(".fluid/plugins.json"), settings.to_string()).expect("settings");
}

fn app_for(root: &std::path::Path) -> Router {
    crate::app(AppState::try_new_in(root.to_path_buf()).expect("state"))
}

async fn post(app: &Router, path: &str) -> (StatusCode, Value) {
    write_on(app, Method::POST, path, json!({})).await
}

#[tokio::test]
async fn installs_a_verified_manifest_and_lists_it_enabled() {
    let base = catalog_server().await;
    let root = project("install");
    set_catalog(&root, Some(&format!("{base}/catalog.json")));
    let app = app_for(&root);

    let (status, body) = post(&app, "/api/plugins/core-structure/install").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["id"], "core-structure");
    assert_eq!(body["installed"], true);
    assert_eq!(body["installedVersion"], "1.2.0");
    assert_eq!(body["enabled"], true);
    assert_eq!(
        fs::read_to_string(root.join(".fluid/plugins/core-structure/plugin.json")).expect("file"),
        GOOD
    );

    let (_, tabs) = get_on(&app, "/api/review/tabs").await;
    let ids: Vec<&str> = tabs["tabs"]
        .as_array()
        .expect("tabs")
        .iter()
        .filter_map(|tab| tab["id"].as_str())
        .collect();
    assert!(ids.contains(&"core-structure"), "{ids:?}");

    let (_, view) = get_on(&app, "/api/plugins/marketplace").await;
    assert_eq!(view["catalogUrl"], format!("{base}/catalog.json"));
    assert_eq!(view["plugins"][0]["installed"], true);
    assert_eq!(view["plugins"][0]["enabled"], true);
    let _ = fs::remove_dir_all(root);
}

/// The installed ids `/api/plugins` lists on the View port (the built-in tabs are not counted), read
/// from the registry kept in app state.
async fn listed_views(app: &Router) -> Vec<String> {
    let (status, body) = get_on(app, "/api/plugins").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let view = body["ports"]
        .as_array()
        .and_then(|ports| ports.iter().find(|port| port["kind"] == "view"))
        .expect("view port");
    view["plugins"]
        .as_array()
        .expect("plugins")
        .iter()
        .filter(|plugin| plugin["source"] == "installed")
        .filter_map(|plugin| plugin["manifest"]["id"].as_str().map(str::to_string))
        .collect()
}

/// The registry is built once, so only the reload after install, disable and enable can make
/// `/api/plugins` follow them. Removing that reload fails this test.
#[tokio::test]
async fn the_plugin_listing_follows_install_disable_and_enable_without_a_restart() {
    let base = catalog_server().await;
    let root = project("registry-follows");
    set_catalog(&root, Some(&format!("{base}/catalog.json")));
    let app = app_for(&root);
    assert!(listed_views(&app).await.is_empty());

    let (status, body) = post(&app, "/api/plugins/core-structure/install").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(listed_views(&app).await, ["core-structure"]);

    let (status, body) = post(&app, "/api/plugins/core-structure/disable").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(listed_views(&app).await.is_empty());

    let (status, body) = post(&app, "/api/plugins/core-structure/enable").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(listed_views(&app).await, ["core-structure"]);
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_checksum_mismatch_is_refused_and_nothing_is_written() {
    let base = catalog_server().await;
    let root = project("tampered");
    set_catalog(&root, Some(&format!("{base}/catalog.json")));
    let app = app_for(&root);

    let (status, body) = post(&app, "/api/plugins/tampered/install").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "checksumMismatch");
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|m| m.contains("checksum mismatch"))
    );
    assert!(!root.join(".fluid/plugins/tampered").exists());
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_manifest_that_claims_another_id_is_refused() {
    let base = catalog_server().await;
    let root = project("renamed");
    set_catalog(&root, Some(&format!("{base}/catalog.json")));
    let app = app_for(&root);

    let (status, body) = post(&app, "/api/plugins/renamed/install").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "manifestMismatch");
    assert!(!root.join(".fluid/plugins/renamed").exists());
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn an_id_the_catalog_does_not_list_is_not_found() {
    let base = catalog_server().await;
    let root = project("ghost");
    set_catalog(&root, Some(&format!("{base}/catalog.json")));
    let app = app_for(&root);

    let (status, body) = post(&app, "/api/plugins/ghost/install").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["code"], "notInCatalog");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn an_unreachable_catalog_is_a_typed_bad_gateway() {
    let root = project("offline");
    set_catalog(&root, Some(&dead_url().await));
    let app = app_for(&root);

    let (status, body) = get_on(&app, "/api/plugins/marketplace").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert_eq!(body["code"], "catalogUnavailable");

    let (status, body) = post(&app, "/api/plugins/core-structure/install").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert_eq!(body["code"], "catalogUnavailable");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_catalog_that_is_not_json_or_too_large_is_refused() {
    let base = catalog_server().await;
    let root = project("bad-catalog");
    let app = app_for(&root);

    set_catalog(&root, Some(&format!("{base}/broken.json")));
    let (status, body) = get_on(&app, "/api/plugins/marketplace").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "invalidCatalog");

    set_catalog(&root, Some(&format!("{base}/huge.json")));
    let (status, body) = get_on(&app, "/api/plugins/marketplace").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert_eq!(body["code"], "catalogUnavailable");
    assert!(body["error"].as_str().is_some_and(|m| m.contains("larger")));
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_project_without_a_catalog_has_an_empty_marketplace() {
    let root = project("no-catalog");
    set_catalog(&root, None);
    let app = app_for(&root);

    let (status, view) = get_on(&app, "/api/plugins/marketplace").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["catalogUrl"], Value::Null);
    assert_eq!(view["plugins"], json!([]));
    let builtins = view["builtins"].as_array().expect("builtins");
    assert!(builtins.iter().all(|b| b["enabled"] == true), "{view}");
    let ids: Vec<&str> = builtins.iter().filter_map(|b| b["id"].as_str()).collect();
    for id in [
        "workspace:git",
        "forge:github",
        "model",
        "structure",
        "linked-tests",
        "change-shape",
        "blast-radius",
    ] {
        assert!(ids.contains(&id), "{id} listed in {ids:?}");
    }

    let (status, body) = post(&app, "/api/plugins/core-structure/install").await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "notConfigured");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn disable_hides_a_plugin_from_review_tabs_and_enable_restores_it() {
    let base = catalog_server().await;
    let root = project("toggle");
    set_catalog(&root, Some(&format!("{base}/catalog.json")));
    let app = app_for(&root);
    let (status, _) = post(&app, "/api/plugins/core-structure/install").await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = post(&app, "/api/plugins/core-structure/disable").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "id": "core-structure", "enabled": false }));
    let settings = fs::read_to_string(root.join(".fluid/plugins.json")).expect("settings");
    assert!(settings.contains("\"core-structure\""), "{settings}");
    let (_, tabs) = get_on(&app, "/api/review/tabs").await;
    assert!(!tabs.to_string().contains("core-structure"), "{tabs}");
    let (_, view) = get_on(&app, "/api/plugins/marketplace").await;
    assert_eq!(view["plugins"][0]["installed"], true);
    assert_eq!(view["plugins"][0]["enabled"], false);

    let (status, body) = post(&app, "/api/plugins/core-structure/enable").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "id": "core-structure", "enabled": true }));
    let (_, tabs) = get_on(&app, "/api/review/tabs").await;
    assert!(tabs.to_string().contains("core-structure"), "{tabs}");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_switch_works_while_the_catalog_is_offline() {
    let base = catalog_server().await;
    let root = project("offline-switch");
    set_catalog(&root, Some(&format!("{base}/catalog.json")));
    let app = app_for(&root);
    let (status, _) = post(&app, "/api/plugins/core-structure/install").await;
    assert_eq!(status, StatusCode::OK);

    set_catalog(&root, Some(&dead_url().await));
    let (status, body) = post(&app, "/api/plugins/core-structure/disable").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn enable_and_disable_refuse_a_plugin_that_is_not_installed() {
    let root = project("not-installed");
    set_catalog(&root, None);
    let app = app_for(&root);

    for path in [
        "/api/plugins/core-structure/disable",
        "/api/plugins/core-structure/enable",
        "/api/plugins/Bad_Id/disable",
    ] {
        let (status, body) = post(&app, path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {body}");
        assert_eq!(body["code"], "notInstalled", "{path}");
    }
    let _ = fs::remove_dir_all(root);
}

fn builtin_state(view: &Value, id: &str) -> Value {
    view["builtins"]
        .as_array()
        .and_then(|all| all.iter().find(|b| b["id"] == id))
        .cloned()
        .unwrap_or(Value::Null)
}

#[tokio::test]
async fn a_builtin_can_be_switched_off_and_back_on_and_leaves_the_registry() {
    let root = project("builtin-toggle");
    set_catalog(&root, None);
    let app = app_for(&root);
    let registered =
        |plugins: &Value, id: &str| plugins.to_string().contains(&format!("\"id\":\"{id}\""));
    let (_, before) = get_on(&app, "/api/plugins").await;
    assert!(registered(&before, "forge:gitlab"), "{before}");

    let (status, body) = post(&app, "/api/plugins/forge:gitlab/disable").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "id": "forge:gitlab", "enabled": false }));
    let settings = fs::read_to_string(root.join(".fluid/plugins.json")).expect("settings");
    assert!(settings.contains("forge:gitlab"), "{settings}");
    let (_, view) = get_on(&app, "/api/plugins/marketplace").await;
    assert_eq!(builtin_state(&view, "forge:gitlab")["enabled"], false);
    assert_eq!(builtin_state(&view, "forge:github")["enabled"], true);
    let (_, after) = get_on(&app, "/api/plugins").await;
    assert!(!registered(&after, "forge:gitlab"), "{after}");
    assert!(registered(&after, "forge:github"), "{after}");

    let (status, _) = post(&app, "/api/plugins/forge:gitlab/enable").await;
    assert_eq!(status, StatusCode::OK);
    let (_, again) = get_on(&app, "/api/plugins").await;
    assert!(registered(&again, "forge:gitlab"), "{again}");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn plugin_settings_round_trip_and_keep_the_rest_of_the_file() {
    let root = project("plugin-settings");
    fs::create_dir_all(root.join(".fluid")).expect("fluid dir");
    fs::write(
        root.join(".fluid/plugins.json"),
        json!({
            "version": 1,
            "catalogUrl": "https://plugins.example.com/catalog.json",
            "disabled": ["model"]
        })
        .to_string(),
    )
    .expect("settings");
    let app = app_for(&root);

    let (status, body) = get_on(&app, "/api/plugins/settings").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "structure": { "showAllNodes": false } }));

    let (status, body) = write_on(
        &app,
        Method::PUT,
        "/api/plugins/settings",
        json!({ "structure": { "showAllNodes": true } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "structure": { "showAllNodes": true } }));

    let settings = fs::read_to_string(root.join(".fluid/plugins.json")).expect("settings");
    assert!(
        settings.contains("https://plugins.example.com/catalog.json"),
        "{settings}"
    );
    assert!(settings.contains("\"model\""), "{settings}");
    assert!(settings.contains("\"showAllNodes\": true"), "{settings}");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_marketplace_view_carries_the_plugin_settings_without_a_catalog() {
    let root = project("plugin-settings-view");
    set_catalog(&root, None);
    let app = app_for(&root);

    let (status, body) = write_on(
        &app,
        Method::PUT,
        "/api/plugins/settings",
        json!({ "structure": { "showAllNodes": true } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, view) = get_on(&app, "/api/plugins/marketplace").await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["pluginSettings"]["structure"]["showAllNodes"], true);
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_workspace_builtin_is_required_and_stays_on() {
    let root = project("builtin-required");
    set_catalog(&root, None);
    let app = app_for(&root);

    let (status, body) = post(&app, "/api/plugins/workspace:git/disable").await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "required");
    let (_, view) = get_on(&app, "/api/plugins/marketplace").await;
    let git = builtin_state(&view, "workspace:git");
    assert_eq!(
        (git["enabled"].clone(), git["required"].clone()),
        (json!(true), json!(true))
    );
    let _ = fs::remove_dir_all(root);
}
