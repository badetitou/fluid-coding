//! `analysis/inspect` over `GET /api/inspect` with installed WASM plugins (ADR-0067 slice 3): the
//! reference module's section shows up; a module that answers something else is that section's typed
//! `failed`, and the endpoint still answers.

use std::fs;

use axum::http::StatusCode;
use serde_json::json;

use super::{Run, install, ref_module, scripted};
use crate::{
    AppState, plugin_registry,
    process_plugin::tests::{
        analysis_tests::{activate_ready, ready_model},
        inspect_tests::{encode, inspect_field, key_of},
    },
    routes::test_support::get_on,
};

/// Adds the `inspect` field to the manifest `install` wrote.
fn declare_inspect(root: &std::path::Path, id: &str) {
    let path = root.join(".fluid/plugins").join(id).join("plugin.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).expect("manifest")).expect("json");
    manifest["inspect"] = inspect_field();
    fs::write(path, manifest.to_string()).expect("manifest");
}

#[tokio::test]
async fn a_wasm_plugin_section_shows_up_and_a_bad_answer_stays_in_its_section() {
    let (root, _unused) = ready_model("wasm-inspect").await;
    let bytes = fs::read(ref_module()).expect("the checked-in reference module");
    install(&root, "refwasm", json!({}), &bytes);
    declare_inspect(&root, "refwasm");
    // This module answers `analysis/inspect` with its results array: not `{ state, data }`.
    install(
        &root,
        "w-bad",
        json!({}),
        &scripted("w-bad", &Run::Ok, "", 40),
    );
    declare_inspect(&root, "w-bad");
    // Declared nothing: never asked.
    install(&root, "w-quiet", json!({}), &bytes);

    let state = AppState::try_new_in(root.clone()).expect("state");
    activate_ready(&state.inner.model, &root).await;
    plugin_registry::refresh(&state, Some(root.clone())).await;
    let key = key_of(&state, "a").await;
    let app = crate::app(state);

    let (status, body) = get_on(&app, &format!("/api/inspect?key={}", encode(&key))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let sections = body["sections"].as_array().expect("sections");
    let from = |source: &str| sections.iter().find(|s| s["source"] == source);
    let ok = from("refwasm").unwrap_or_else(|| panic!("no refwasm section: {body}"));
    assert_eq!(ok["state"], "ready", "{ok}");
    assert_eq!(ok["data"]["view"], "metrics");
    assert_eq!(ok["data"]["items"][0]["value"], key.as_str());
    assert!(
        ok["data"]["items"][2]["value"]
            .as_u64()
            .is_some_and(|n| n >= 1)
    );
    let bad = from("w-bad").unwrap_or_else(|| panic!("no w-bad section: {body}"));
    assert_eq!(bad["state"], "failed");
    assert_eq!(bad["problem"]["code"], "process_bad_result");
    assert!(
        from("w-quiet").is_none(),
        "a plugin without the field is never asked"
    );
    assert!(from("model").is_some_and(|s| s["state"] == "ready"));
    let _ = fs::remove_dir_all(root);
}
