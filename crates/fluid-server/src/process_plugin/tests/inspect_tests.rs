//! `analysis/inspect` over `GET /api/inspect` with installed process plugins (ADR-0067 slice 3): the
//! reference plugin's section shows up beside the built-in ones; a slow, crashing or failing plugin is
//! that section's typed state and the endpoint still answers.

use std::{fs, path::Path, time::Instant};

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::{
    analysis_tests::{activate_ready, ready_model},
    fixture_dir,
};
use crate::{AppState, model_service::Snapshot, plugin_registry, routes::test_support::get_on};

/// Percent-encodes an entity key for a query string.
pub(crate) fn encode(key: &str) -> String {
    key.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// The key of the entity named `name` in the state's ready Model.
pub(crate) async fn key_of(state: &AppState, name: &str) -> String {
    let Snapshot::Ready { index, .. } = state.inner.model.snapshot().await else {
        panic!("the model is ready");
    };
    let index = index.lock().expect("lock");
    index
        .model()
        .entities()
        .find(|entity| entity.name() == name)
        .map(|entity| entity.key().to_string())
        .expect("entity")
}

/// The `inspect` field of an installed manifest: one section, `kinds`.
pub(crate) fn inspect_field() -> Value {
    json!({ "sections": [{ "id": "kinds", "title": "Kind facts" }] })
}

fn install(root: &Path, id: &str, mode: &str, config: Value) {
    let dir = root.join(".fluid/plugins").join(id);
    fs::create_dir_all(&dir).expect("plugin dir");
    fs::copy(
        fixture_dir().join("ref_analysis.py"),
        dir.join("ref_analysis.py"),
    )
    .expect("script");
    let manifest = json!({
        "id": id, "label": id, "kind": "analysis", "version": "1.0.0", "runtime": "process",
        "permissions": ["workspace:read", "process:spawn"],
        "inspect": inspect_field(),
        "config": merged(id, mode, config),
    });
    fs::write(dir.join("plugin.json"), manifest.to_string()).expect("manifest");
}

fn merged(id: &str, mode: &str, extra: Value) -> Value {
    let mut config = json!({
        "command": "python3", "args": ["-I", "./ref_analysis.py", mode], "env": { "REF_ID": id },
    });
    if let (Some(config), Some(extra)) = (config.as_object_mut(), extra.as_object()) {
        config.extend(extra.clone());
    }
    config
}

#[tokio::test]
async fn a_process_plugin_section_shows_up_and_its_failures_stay_in_their_section() {
    let (root, _unused) = ready_model("inspect-process").await;
    install(&root, "p-ok", "ok", json!({}));
    install(&root, "p-fail", "inspectfail", json!({}));
    install(&root, "p-slow", "slow", json!({ "timeoutMs": 1500 }));
    install(&root, "p-crash", "crash", json!({}));
    install(&root, "p-unknown", "unknown", json!({}));
    let state = AppState::try_new_in(root.clone()).expect("state");
    activate_ready(&state.inner.model, &root).await;
    plugin_registry::refresh(&state, Some(root.clone())).await;
    let key = key_of(&state, "a").await;
    let app = crate::app(state);

    let started = Instant::now();
    let (status, body) = get_on(&app, &format!("/api/inspect?key={}", encode(&key))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let sections = body["sections"].as_array().expect("sections");
    let find = |source: &str| {
        sections
            .iter()
            .find(|s| s["source"] == source)
            .unwrap_or_else(|| panic!("no section from {source}: {body}"))
    };
    let ok = find("p-ok");
    assert_eq!(ok["id"], "kinds");
    assert_eq!(ok["title"], "Kind facts");
    assert_eq!(ok["state"], "ready", "{ok}");
    assert_eq!(ok["data"]["view"], "metrics");
    assert_eq!(ok["data"]["items"][0]["value"], key.as_str());
    assert_eq!(ok["data"]["items"][4]["value"], body["generation"]);
    let failed = find("p-fail");
    assert_eq!(failed["state"], "failed");
    assert_eq!(failed["problem"]["code"], "ref_inspect_failed");
    assert_eq!(find("p-slow")["problem"]["code"], "process_timeout");
    assert_eq!(find("p-crash")["problem"]["code"], "process_crashed");
    assert_eq!(find("p-unknown")["state"], "unsupported");
    for source in ["p-slow", "p-crash", "p-fail", "p-unknown"] {
        assert!(find(source)["data"].is_null(), "{source}");
    }
    // The built-in sections are still there, and the whole answer stayed bounded.
    assert_eq!(find("model")["state"], "ready");
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    let _ = fs::remove_dir_all(root);
}
