//! Installed process manifests in `.fluid/plugins/<id>/`: bound to the generic adapters, or listed
//! unbound with a reason; and the route that serves a process analysis result.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::{
    analysis_tests::{activate_ready, ready_model},
    fixture_dir, temp_path,
};
use crate::{
    AppState,
    model_service::ModelService,
    plugin_registry,
    process_plugin::export::{Exported, export},
    routes::test_support::get_on,
};

/// Writes `.fluid/plugins/<id>/plugin.json` and copies the reference `scripts` next to it.
fn install(root: &Path, id: &str, manifest: &Value, scripts: &[&str]) {
    let dir = root.join(".fluid/plugins").join(id);
    fs::create_dir_all(&dir).expect("plugin dir");
    for script in scripts {
        fs::copy(fixture_dir().join(script), dir.join(script)).expect("copy script");
    }
    fs::write(dir.join("plugin.json"), manifest.to_string()).expect("manifest");
}

fn analysis_manifest(id: &str, mode: &str) -> Value {
    json!({
        "id": id, "label": "Stats", "kind": "analysis", "version": "1.0.0", "runtime": "process",
        "permissions": ["workspace:read", "process:spawn"],
        "config": { "command": "python3", "args": ["-I", "./ref_analysis.py", mode] },
    })
}

fn forge_manifest(provider: Option<&str>) -> Value {
    let mut config = json!({ "command": "python3", "args": ["-I", "./ref_forge.py"] });
    if let (Some(provider), Some(object)) = (provider, config.as_object_mut()) {
        object.insert("provider".into(), json!(provider));
    }
    json!({
        "id": "refforge", "label": "Ref forge", "kind": "forge", "version": "1.0.0",
        "runtime": "process", "capabilities": ["forge/listReviews"],
        "permissions": ["network:out", "process:spawn"], "config": config,
    })
}

fn project(name: &str) -> PathBuf {
    let root = temp_path(name);
    fs::create_dir_all(&root).expect("project");
    root
}

fn registry_of(root: &Path, model: Option<&Arc<ModelService>>) -> plugin_registry::PluginSnapshot {
    plugin_registry::snapshot_with_model(
        Vec::new(),
        crate::analysis_plugins::standalone_analyses(),
        plugin_registry::builtin_workspaces(),
        Some(root),
        model,
    )
}

#[tokio::test]
async fn an_installed_process_analysis_serves_its_result_over_the_api() {
    let (root, _unused) = ready_model("api").await;
    install(
        &root,
        "refstats",
        &analysis_manifest("refstats", "ok"),
        &["ref_analysis.py"],
    );
    let view = json!({
        "id": "refview", "label": "Ref view", "kind": "view", "version": "1.0.0",
        "runtime": "web", "slots": ["review.tab"],
        "config": { "binding": { "analysis": "refstats", "result": "report" } },
    });
    install(&root, "refview", &view, &[]);
    let state = AppState::try_new_in(root.clone()).expect("state");
    // The real path: the state's own Model service, the normal registry builder.
    activate_ready(&state.inner.model, &root).await;
    plugin_registry::refresh(&state, Some(root.clone())).await;
    assert!(
        state.plugins().await.refused.is_empty(),
        "{:?}",
        state.plugins().await.refused
    );
    let model = state.inner.model.clone();
    let app = crate::app(state);

    let (status, listing) = get_on(&app, "/api/plugins").await;
    assert_eq!(status, StatusCode::OK);
    let analysis = listing["ports"]
        .as_array()
        .and_then(|ports| ports.iter().find(|port| port["kind"] == "analysis"))
        .and_then(|port| port["plugins"].as_array())
        .and_then(|plugins| {
            plugins
                .iter()
                .find(|plugin| plugin["manifest"]["id"] == "refstats")
        })
        .cloned()
        .expect("refstats is listed");
    assert_eq!(analysis["bound"], true);
    assert_eq!(analysis["source"], "installed");

    let (status, body) = get_on(&app, "/api/analysis/refstats/report").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["state"], "ready");
    assert!(
        body["data"]["entities"].as_u64().is_some_and(|n| n >= 2),
        "{body}"
    );
    let snapshot_file = PathBuf::from(body["data"]["modelSnapshot"].as_str().expect("path"));
    assert!(snapshot_file.is_file());
    let (_, again) = get_on(&app, "/api/analysis/refstats/report").await;
    assert_eq!(
        again["data"]["modelSnapshot"],
        body["data"]["modelSnapshot"]
    );
    match export(&model, None).await.expect("export") {
        Exported::Ready(export) => {
            assert!(!export.written, "the second call reused the file");
            assert_eq!(export.snapshot, snapshot_file);
        }
        Exported::NotReady(_) => panic!("the model is ready"),
    }

    let (status, _) = get_on(&app, "/api/analysis/refstats/nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, body) = get_on(&app, "/api/analysis/absent/x").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "analysis_unbound");

    // The reference plugin answers the `metrics` display shape.
    assert_eq!(again["data"]["view"], "metrics");
    assert_eq!(again["data"]["items"][0]["label"], "Entities");

    // The View of that result is a review tab drawn by the `plugin-result` renderer (R4i).
    let (_, tabs) = get_on(&app, "/api/review/tabs").await;
    let tab = tabs["tabs"]
        .as_array()
        .and_then(|tabs| tabs.iter().find(|tab| tab["id"] == "refview"))
        .cloned()
        .expect("the View is a review tab");
    assert_eq!(tab["bound"], true);
    assert_eq!(tab["renderer"], "plugin-result");
    assert_eq!(
        tab["binding"],
        json!({ "analysis": "refstats", "result": "report" })
    );
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_misbehaving_process_answers_the_route_with_a_status_and_a_process_code() {
    let (root, _unused) = ready_model("route-errors").await;
    let flag = root.join("flag");
    let cases = [
        ("slow", json!({ "timeoutMs": 1500 }), "process_timeout"),
        (
            "huge",
            json!({ "maxOutputBytes": 2048 }),
            "process_output_too_large",
        ),
        ("garbage", json!({}), "process_protocol_error"),
        ("flaky-handshake", json!({}), "process_handshake_mismatch"),
        ("crash", json!({}), "process_crashed"),
    ];
    for (mode, extra, _) in &cases {
        let id = format!("ref-{mode}");
        let mut manifest = analysis_manifest(&id, mode);
        manifest["config"]["env"] = json!({ "REF_ID": id, "REF_FLAG": flag.to_string_lossy() });
        for (key, value) in extra.as_object().into_iter().flatten() {
            manifest["config"][key] = value.clone();
        }
        install(&root, &id, &manifest, &["ref_analysis.py"]);
    }
    let state = AppState::try_new_in(root.clone()).expect("state");
    activate_ready(&state.inner.model, &root).await;
    plugin_registry::refresh(&state, Some(root.clone())).await;
    // The handshake was fine at discovery; now it changes its answer.
    fs::write(&flag, "x").expect("flag");
    let app = crate::app(state);
    for (mode, _, code) in &cases {
        let (status, body) = get_on(&app, &format!("/api/analysis/ref-{mode}/report")).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{mode}: {body}");
        assert_eq!(body["code"], *code, "{mode}: {body}");
    }
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_plugin_that_cannot_run_stays_listed_unbound_with_the_reason() {
    let root = project("unbound");
    let model = Arc::new(ModelService::default());
    install(
        &root,
        "refstats",
        &analysis_manifest("refstats", "badid"),
        &["ref_analysis.py"],
    );
    let mut wasm = analysis_manifest("wasmy", "ok");
    wasm["runtime"] = json!("wasm");
    install(&root, "wasmy", &wasm, &[]);
    let mut escaping = analysis_manifest("escapes", "ok");
    escaping["config"]["command"] = json!("../../outside.sh");
    install(&root, "escapes", &escaping, &[]);
    install(&root, "refforge", &forge_manifest(None), &["ref_forge.py"]);

    let snapshot = registry_of(&root, Some(&model));
    let reason = |id: &str| {
        assert!(!snapshot.registry.is_bound(id), "{id} should be unbound");
        snapshot.registry.unbound_reason_of(id).unwrap_or_default()
    };
    assert!(
        reason("refstats").contains("handshake refused"),
        "{}",
        reason("refstats")
    );
    // A wasm analysis is bound by the R4h runtime; this one names no module.
    assert!(reason("wasmy").contains("needs an `entry`"));
    assert!(reason("escapes").contains("leaves the plugin directory"));
    assert!(reason("refforge").contains("provider"));

    // Without a Model service to feed it, a process analysis is not bound either.
    let fed = project("unfed");
    install(
        &fed,
        "refstats",
        &analysis_manifest("refstats", "ok"),
        &["ref_analysis.py"],
    );
    let snapshot = registry_of(&fed, None);
    assert!(
        snapshot
            .registry
            .unbound_reason_of("refstats")
            .is_some_and(|r| r.contains("Model"))
    );
    let _ = fs::remove_dir_all(root);
    let _ = fs::remove_dir_all(fed);
}

#[tokio::test]
async fn hung_plugins_delay_the_build_by_one_deadline_not_one_each() {
    let root = project("hung");
    let model = Arc::new(ModelService::default());
    for id in ["hung-a", "hung-b"] {
        let mut manifest = analysis_manifest(id, "hangresults");
        manifest["config"]["env"] = json!({ "REF_ID": id });
        manifest["config"]["timeoutMs"] = json!(2000);
        install(&root, id, &manifest, &["ref_analysis.py"]);
    }
    let started = std::time::Instant::now();
    let snapshot = registry_of(&root, Some(&model));
    let took = started.elapsed();
    for id in ["hung-a", "hung-b"] {
        let reason = snapshot.registry.unbound_reason_of(id).unwrap_or_default();
        assert!(reason.contains("did not list its results"), "{reason}");
        assert!(reason.contains("2000 ms"), "{reason}");
    }
    assert!(took >= std::time::Duration::from_millis(1900), "{took:?}");
    assert!(
        took < std::time::Duration::from_millis(3800),
        "two sequential discoveries would take 4 s: {took:?}"
    );
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn an_installed_process_forge_is_bound_and_answers_list_reviews() {
    let root = project("forge");
    install(
        &root,
        "refforge",
        &forge_manifest(Some("github")),
        &["ref_forge.py"],
    );
    let snapshot = registry_of(&root, Some(&Arc::new(ModelService::default())));
    let forge = snapshot.registry.forge("refforge").expect("bound");
    assert!(forge.supports(fluid_core::ForgeOperation::ListReviews));
    assert!(!forge.supports(fluid_core::ForgeOperation::CreateReview));
    let reviews = forge
        .list_reviews(&super::forge_tests::credentials(), None)
        .await
        .expect("reviews");
    assert_eq!(reviews.len(), 2);
    let _ = fs::remove_dir_all(root);
}
