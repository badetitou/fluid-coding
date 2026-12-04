//! An installed process Forge plugin chosen for `github` serves that provider's accounts: the board
//! refresh and `listReviews` reach it (the scripted `ref_forge.py`, which logs each call), the token
//! only ever travels in the call's params, and a chosen plugin that is gone is a typed error.

use std::{fs, path::Path};

use axum::{
    Router,
    http::{Method, StatusCode},
};
use serde_json::{Value, json};

use super::{
    forge_plugin_task_tests::{TOKEN, connect, temp, workspace},
    test_support::{get_on, write_on},
};
use crate::{AppState, plugin_registry, process_plugin::tests::fixture_dir};

fn install(root: &Path, log: &Path) {
    let dir = root.join(".fluid/plugins/refforge");
    fs::create_dir_all(&dir).expect("plugin dir");
    fs::copy(fixture_dir().join("ref_forge.py"), dir.join("ref_forge.py")).expect("script");
    let manifest = json!({
        "id": "refforge", "label": "Ref forge", "kind": "forge", "version": "1.0.0",
        "runtime": "process",
        "capabilities": ["forge/listReviews", "forge/listIssues", "forge/openReviews"],
        "permissions": ["network:out", "process:spawn"],
        "config": {
            "command": "python3", "provider": "github", "host": "github.com",
            "args": ["-I", "./ref_forge.py", "log", log.to_string_lossy()],
        },
    });
    fs::write(dir.join("plugin.json"), manifest.to_string()).expect("manifest");
}

async fn app_with_plugin() -> (Router, AppState, std::path::PathBuf, std::path::PathBuf) {
    let root = workspace("unused");
    let log = temp("log").join("calls.jsonl");
    install(&root, &log);
    let state = AppState::try_new_in(root.clone()).expect("state");
    connect(&state, None).await;
    plugin_registry::refresh(&state, Some(root.clone())).await;
    (crate::app(state.clone()), state, root, log)
}

fn calls(log: &Path) -> Vec<Value> {
    fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).expect("log line"))
        .collect()
}

async fn choose(app: &Router, provider: &str, plugin: Value) -> (StatusCode, Value) {
    let patch = json!({ "forgePlugins": { provider: plugin } });
    write_on(app, Method::PATCH, "/api/settings/general", patch).await
}

#[tokio::test]
async fn the_view_lists_the_plugins_that_serve_each_provider() {
    let (app, ..) = app_with_plugin().await;
    let (status, view) = get_on(&app, "/api/settings/general").await;
    assert_eq!(status, StatusCode::OK, "{view}");
    let providers = view["forgePlugins"].as_array().expect("forgePlugins");
    let github = &providers[0];
    assert_eq!(github["provider"], "github");
    assert_eq!(github["selected"], "forge:github");
    assert_eq!(github["error"], Value::Null);
    let ids: Vec<&str> = github["plugins"]
        .as_array()
        .expect("plugins")
        .iter()
        .filter_map(|plugin| plugin["id"].as_str())
        .collect();
    assert_eq!(ids, ["forge:github", "refforge"]);
    assert_eq!(providers[1]["provider"], "gitlab");
    assert_eq!(providers[1]["plugins"].as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn a_plugin_that_does_not_serve_the_provider_is_refused_with_a_400() {
    let (app, ..) = app_with_plugin().await;
    let (status, body) = choose(&app, "gitlab", json!("refforge")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "invalid_forge_plugin", "{body}");
    let (status, _) = choose(&app, "github", json!("not-installed")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = choose(&app, "gitea", json!("refforge")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "an unknown provider");
    let (_, view) = get_on(&app, "/api/settings/general").await;
    assert_eq!(
        view["forgePlugins"][0]["selected"], "forge:github",
        "{view}"
    );
}

#[tokio::test]
async fn the_chosen_process_forge_serves_the_board_and_reviews_with_the_token_in_params() {
    let (app, _state, _root, log) = app_with_plugin().await;
    let (status, view) = choose(&app, "github", json!("refforge")).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["forgePlugins"][0]["selected"], "refforge");

    let (status, tasks) = get_on(&app, "/api/tasks?source=github").await;
    assert_eq!(status, StatusCode::OK, "{tasks}");
    let (status, reviews) = write_on(
        &app,
        Method::POST,
        "/api/forge",
        json!({ "kind": "listReviews", "accountId": "acct-gh-1" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reviews}");
    assert!(
        reviews.to_string().contains("Reference review 7"),
        "{reviews}"
    );

    let seen = calls(&log);
    let methods: Vec<&str> = seen.iter().filter_map(|c| c["method"].as_str()).collect();
    assert_eq!(
        methods,
        ["forge/listIssues", "forge/openReviews", "forge/listReviews"]
    );
    for call in &seen {
        assert_eq!(call["token"], TOKEN, "the token arrived in the params");
        let outside = json!([call["argv"], call["env"]]).to_string();
        assert!(
            !outside.contains(TOKEN),
            "the token leaked outside the params"
        );
    }
    assert!(!view.to_string().contains(TOKEN) && !reviews.to_string().contains(TOKEN));
}

#[tokio::test]
async fn a_chosen_plugin_that_is_uninstalled_is_a_typed_error_not_a_fallback() {
    let (app, state, root, log) = app_with_plugin().await;
    let (status, _) = choose(&app, "github", json!("refforge")).await;
    assert_eq!(status, StatusCode::OK);
    fs::remove_dir_all(root.join(".fluid/plugins/refforge")).expect("uninstall");
    plugin_registry::refresh(&state, Some(root)).await;

    let (status, view) = get_on(&app, "/api/settings/general").await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["forgePlugins"][0]["selected"], "refforge");
    assert!(
        view["forgePlugins"][0]["error"]
            .as_str()
            .is_some_and(|error| error.contains("refforge")),
        "the settings view reports it: {view}"
    );
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/forge",
        json!({ "kind": "listReviews", "accountId": "acct-gh-1" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body.to_string().contains("not installed or not bound"),
        "{body}"
    );
    let (status, body) = get_on(&app, "/api/tasks?source=github").await;
    assert!(status.is_server_error(), "{status} {body}");
    assert!(
        calls(&log).is_empty(),
        "nothing fell back to another plugin"
    );

    // Clearing the choice returns to the built-in.
    let (status, view) = choose(&app, "github", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["forgePlugins"][0]["selected"], "forge:github");
}
