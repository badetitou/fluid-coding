//! `WasmAnalysis` over a real Model: the reference module computes its report from the inline
//! snapshot; a module that cannot answer its handshake or results is never bound.

use std::{fs, sync::Arc};

use fluid_core::{
    AnalysisError, AnalysisOutput, AnalysisPort, AnalysisRequest, AnalysisState, PluginManifest,
};
use serde_json::{Value, json};

use super::{Run, manifest, plugin_dir, ref_module, scripted, spec};
use crate::{
    model_service::ModelService,
    process_plugin::{
        export::{Exported, export},
        tests::analysis_tests::ready_model,
    },
    wasm_plugin::WasmAnalysis,
};

fn discover(id: &str, module: &[u8], model: &Arc<ModelService>) -> Result<WasmAnalysis, String> {
    let dir = plugin_dir("analysis", module);
    let manifest: PluginManifest = manifest(id, json!({}));
    let found = WasmAnalysis::discover(manifest, spec(id, &dir, json!({})), model.clone());
    let _ = fs::remove_dir_all(dir);
    found
}

fn data(output: AnalysisOutput) -> Value {
    match output {
        AnalysisOutput::Plugin(result) => {
            assert_eq!(result.state, AnalysisState::Ready);
            result.data
        }
        other => panic!("expected a plugin result, got {other:?}"),
    }
}

#[tokio::test]
async fn the_reference_module_computes_its_report_from_the_inline_snapshot() {
    let (root, model) = ready_model("wasm-report").await;
    let bytes = fs::read(ref_module()).expect("the checked-in reference module");
    let analysis = discover("refwasm", &bytes, &model).expect("bound");
    assert_eq!(analysis.results(), ["refwasm.report"]);
    let data = data(
        analysis
            .run(AnalysisRequest::new("refwasm.report"))
            .await
            .expect("answer"),
    );
    // The module counted what the kernel copied in: the same numbers as the snapshot file.
    let Exported::Ready(exported) = export(&model, None).await.expect("export") else {
        panic!("the model is ready");
    };
    let file: Value =
        serde_json::from_slice(&fs::read(&exported.snapshot).expect("snapshot")).expect("json");
    let count = |name: &str| file[name].as_array().map_or(0, Vec::len);
    assert!(count("entities") >= 2);
    assert_eq!(data["entities"], count("entities"));
    assert_eq!(data["relations"], count("relations"));
    // The `table` display shape: one row per entity kind, counts adding up to the entities.
    assert_eq!(data["view"], "table");
    assert_eq!(data["columns"], json!(["Kind", "Entities"]));
    let rows = data["rows"].as_array().expect("rows");
    assert!(!rows.is_empty());
    let total: u64 = rows.iter().filter_map(|row| row[1].as_u64()).sum();
    assert_eq!(total as usize, count("entities"));
    assert_eq!(data["result"], "refwasm.report");
    assert_eq!(data["root"], root.to_string_lossy().as_ref());
    assert_eq!(data["changedPaths"], json!([]));
    assert!(data["base"].is_null());
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_review_state_travels_inline_when_present_and_is_omitted_when_absent() {
    use fluid_core::{ReviewState, ReviewStateFile, ReviewStatus, ReviewTotals};
    let (root, model) = ready_model("wasm-review").await;
    let bytes = fs::read(ref_module()).expect("the checked-in reference module");
    let analysis = discover("refwasm", &bytes, &model).expect("bound");
    let none = data(
        analysis
            .run(AnalysisRequest::new("refwasm.report"))
            .await
            .expect("answer"),
    );
    assert!(none.get("reviewState").is_none());
    let review = ReviewState {
        revision: 2,
        totals: ReviewTotals {
            files: 1,
            skimmed: 1,
            ..ReviewTotals::default()
        },
        files: vec![ReviewStateFile {
            path: "src/a.rs".into(),
            status: ReviewStatus::Skimmed,
        }],
    };
    let sent = data(
        analysis
            .run(AnalysisRequest::new("refwasm.report").with_review(Some(review)))
            .await
            .expect("answer"),
    );
    assert_eq!(sent["reviewState"]["revision"], 2);
    assert_eq!(sent["reviewState"]["files"][0]["status"], "skimmed");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_result_the_module_does_not_offer_and_a_model_not_ready_are_not_calls() {
    let (root, model) = ready_model("wasm-states").await;
    let bytes = fs::read(ref_module()).expect("module");
    let analysis = discover("refwasm", &bytes, &model).expect("bound");
    let unknown = analysis.run(AnalysisRequest::new("refwasm.nope")).await;
    assert!(matches!(unknown, Err(AnalysisError::UnknownResult { .. })));
    let waiting = discover("refwasm", &bytes, &Arc::new(ModelService::default())).expect("bound");
    match waiting
        .run(AnalysisRequest::new("refwasm.report"))
        .await
        .expect("a state, not an error")
    {
        AnalysisOutput::Plugin(result) => {
            assert_eq!(result.state, AnalysisState::Failed);
            assert_eq!(result.data["code"], "no_project");
        }
        other => panic!("expected a plugin result, got {other:?}"),
    }
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_module_that_cannot_be_trusted_is_refused_with_its_reason() {
    let model = Arc::new(ModelService::default());
    // The handshake names another id than the manifest.
    let other = scripted("someone-else", &Run::Ok, "", 40);
    let reason = discover("wasmt", &other, &model).err().expect("refused");
    assert!(reason.contains("handshake refused"), "{reason}");
    assert!(reason.contains("someone-else"), "{reason}");
    let wasi = r#"(import "wasi_snapshot_preview1" "proc_exit" (func (param i32)))"#;
    let reason = discover("wasmt", &scripted("wasmt", &Run::Ok, wasi, 40), &model)
        .err()
        .expect("refused");
    assert!(
        reason.contains("wasi_snapshot_preview1.proc_exit"),
        "{reason}"
    );
    let empty = wat::parse_str(r#"(module (memory (export "memory") 1))"#).expect("wat");
    let reason = discover("wasmt", &empty, &model).err().expect("refused");
    assert!(reason.contains("fluid_alloc"), "{reason}");
    let reason = discover("wasmt", b"\0asm nope", &model)
        .err()
        .expect("refused");
    assert!(reason.contains("does not compile"), "{reason}");
}
