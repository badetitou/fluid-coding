//! `GET /api/analysis/{id}/{result}` over installed WASM plugins: the reference module serves its data;
//! every limit and refusal gives its typed code and the server keeps answering.

use std::{fs, time::Instant};

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::{Run, install, ref_module, scripted};
use crate::{
    AppState, plugin_registry,
    process_plugin::tests::analysis_tests::{activate_ready, ready_model},
    routes::test_support::get_on,
};

fn listed(listing: &Value, id: &str) -> Value {
    listing["ports"]
        .as_array()
        .and_then(|ports| ports.iter().find(|port| port["kind"] == "analysis"))
        .and_then(|port| port["plugins"].as_array())
        .and_then(|plugins| plugins.iter().find(|plugin| plugin["manifest"]["id"] == id))
        .cloned()
        .unwrap_or_else(|| panic!("{id} is not listed: {listing}"))
}

#[tokio::test]
async fn the_reference_module_installed_in_a_project_serves_its_result() {
    let (root, _unused) = ready_model("wasm-api").await;
    let bytes = fs::read(ref_module()).expect("the checked-in reference module");
    install(&root, "refwasm", json!({}), &bytes);
    let state = AppState::try_new_in(root.clone()).expect("state");
    activate_ready(&state.inner.model, &root).await;
    plugin_registry::refresh(&state, Some(root.clone())).await;
    assert!(state.plugins().await.refused.is_empty());
    let app = crate::app(state);

    let (status, listing) = get_on(&app, "/api/plugins").await;
    assert_eq!(status, StatusCode::OK);
    let plugin = listed(&listing, "refwasm");
    assert_eq!(plugin["bound"], true, "{plugin}");
    assert_eq!(plugin["manifest"]["runtime"], "wasm");

    let (status, body) = get_on(&app, "/api/analysis/refwasm/report").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["state"], "ready");
    assert!(
        body["data"]["entities"].as_u64().is_some_and(|n| n >= 2),
        "{body}"
    );
    assert_eq!(body["data"]["root"], root.to_string_lossy().as_ref());
    let (status, _) = get_on(&app, "/api/analysis/refwasm/nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn every_limit_and_refusal_is_a_typed_answer_and_the_server_keeps_answering() {
    let (root, _unused) = ready_model("wasm-limits").await;
    let spin_for_a_while = json!({ "fuel": 100_000_000_000u64, "timeoutMs": 150 });
    let cases = [
        (
            "w-fuel",
            Run::Spin,
            json!({ "fuel": 1_000_000 }),
            "wasm_fuel",
        ),
        ("w-time", Run::Spin, spin_for_a_while, "wasm_timeout"),
        (
            "w-memory",
            Run::Grow,
            json!({ "maxMemoryBytes": 4 * 1024 * 1024 }),
            "wasm_memory",
        ),
        (
            "w-output",
            Run::Big,
            json!({ "maxOutputBytes": 1024 }),
            "wasm_output",
        ),
        ("w-trap", Run::Trap, json!({}), "wasm_trap"),
        ("w-abi", Run::Wild, json!({}), "wasm_abi"),
    ];
    for (id, run, config, _) in &cases {
        install(&root, id, config.clone(), &scripted(id, run, "", 40));
    }
    install(
        &root,
        "w-ok",
        json!({}),
        &scripted("w-ok", &Run::Ok, "", 40),
    );
    let wasi = r#"(import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))"#;
    install(
        &root,
        "w-wasi",
        json!({}),
        &scripted("w-wasi", &Run::Ok, wasi, 40),
    );

    let state = AppState::try_new_in(root.clone()).expect("state");
    activate_ready(&state.inner.model, &root).await;
    plugin_registry::refresh(&state, Some(root.clone())).await;
    let app = crate::app(state);
    let started = Instant::now();
    for (id, _, _, code) in &cases {
        let (status, body) = get_on(&app, &format!("/api/analysis/{id}/report")).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{id}: {body}");
        assert_eq!(body["code"], *code, "{id}: {body}");
    }
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());

    // The module that imports a WASI function is listed, unbound, with the import named.
    let (_, listing) = get_on(&app, "/api/plugins").await;
    let wasi = listed(&listing, "w-wasi");
    assert_eq!(wasi["bound"], false);
    let reason = wasi["unboundReason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("wasi_snapshot_preview1.fd_write"),
        "{reason}"
    );
    let (status, body) = get_on(&app, "/api/analysis/w-wasi/report").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "analysis_unbound");

    // After all of that the healthy module still answers.
    let (status, body) = get_on(&app, "/api/analysis/w-ok/report").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["hello"], "wasm");
    let _ = fs::remove_dir_all(root);
}
