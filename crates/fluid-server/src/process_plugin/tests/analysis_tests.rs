//! `ProcessAnalysis` over a real Model and the scripted reference plugin.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use fluid_core::{
    AnalysisError, AnalysisOutput, AnalysisPort, AnalysisRequest, AnalysisState, ModelState,
};
use serde_json::json;

use super::{manifest, spec_of, temp_path};
use crate::{
    model_service::ModelService,
    process_plugin::{
        ProcessAnalysis,
        export::{Exported, export},
    },
};

/// A small Rust project, indexed and ready.
pub(crate) async fn ready_model(name: &str) -> (PathBuf, Arc<ModelService>) {
    let root = temp_path(name);
    fs::create_dir_all(root.join("src")).expect("root");
    fs::write(
        root.join("src/lib.rs"),
        "pub fn a() { b() }\npub fn b() {}\n",
    )
    .expect("source");
    let model = Arc::new(ModelService::default());
    activate_ready(&model, &root).await;
    (root, model)
}

/// Points `model` at `root` and waits until it is ready.
pub(crate) async fn activate_ready(model: &Arc<ModelService>, root: &std::path::Path) {
    model
        .activate(root.to_path_buf(), Arc::new(fluid_index::GitWorkspace))
        .await;
    let deadline = Instant::now() + Duration::from_secs(60);
    while model.status().await.state != ModelState::Ready {
        assert!(Instant::now() < deadline, "the model never became ready");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

pub(super) fn plugin(mode: &str, model: &Arc<ModelService>) -> ProcessAnalysis {
    plugin_with(&[mode], json!({}), model)
}

/// A reference plugin run as `ref_analysis.py <args...>`, with extra manifest `config`.
pub(super) fn plugin_with(
    args: &[&str],
    config: serde_json::Value,
    model: &Arc<ModelService>,
) -> ProcessAnalysis {
    let manifest = manifest("refstats", "analysis", "ref_analysis.py", args, config, &[]);
    let spec = spec_of(&manifest);
    ProcessAnalysis::discover(manifest, spec, model.clone()).expect("discovered")
}

#[tokio::test]
async fn the_process_runs_in_the_plugin_directory_with_its_env_and_args_as_given() {
    let (root, model) = ready_model("echo").await;
    let analysis = plugin_with(
        &["echo", "a b", "--flag=1"],
        json!({ "env": { "REF_EXTRA": "from-manifest" } }),
        &model,
    );
    let data = data(
        analysis
            .run(AnalysisRequest::new("refstats.report"))
            .await
            .expect("answer"),
    );
    let cwd = PathBuf::from(data["cwd"].as_str().expect("cwd"));
    assert_eq!(
        cwd.canonicalize().expect("cwd exists"),
        super::fixture_dir().canonicalize().expect("plugin dir"),
        "cwd is the plugin directory, not the project or the server's"
    );
    assert_eq!(data["argv"], json!(["echo", "a b", "--flag=1"]));
    assert_eq!(data["refExtra"], "from-manifest");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn every_failure_of_the_process_is_a_typed_analysis_error_with_its_code() {
    let (root, model) = ready_model("modes").await;
    let cases = [
        ("slow", json!({ "timeoutMs": 1500 }), "process_timeout"),
        (
            "huge",
            json!({ "maxOutputBytes": 2048 }),
            "process_output_too_large",
        ),
        ("garbage", json!({}), "process_protocol_error"),
        ("wrongid", json!({}), "process_protocol_error"),
        ("crash", json!({}), "process_crashed"),
    ];
    for (mode, config, code) in cases {
        let result = plugin_with(&[mode], config, &model)
            .run(AnalysisRequest::new("refstats.report"))
            .await;
        match result {
            Err(AnalysisError::Internal {
                code: Some(got), ..
            }) => assert_eq!(got, code, "{mode}"),
            other => panic!("{mode}: expected {code}, got {other:?}"),
        }
    }
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_display_modes_answer_each_state_and_shape_the_web_renders() {
    let (root, model) = ready_model("display").await;
    let run = |mode: &'static str| {
        let analysis = plugin(mode, &model);
        async move {
            match analysis.run(AnalysisRequest::new("refstats.report")).await {
                Ok(AnalysisOutput::Plugin(result)) => *result,
                other => panic!("{mode}: expected a plugin result, got {other:?}"),
            }
        }
    };
    let failed = run("failed").await;
    assert_eq!(failed.state, AnalysisState::Failed);
    assert_eq!(failed.data["code"], "ref_failed");
    assert!(failed.data["message"].as_str().is_some());
    assert_eq!(run("unsupported").await.state, AnalysisState::Unsupported);
    let indexing = run("indexing").await;
    assert_eq!(indexing.state, AnalysisState::Indexing);
    assert!(indexing.data.is_null());
    assert_eq!(run("empty").await.data, json!({}));
    let table = run("bigtable").await.data;
    assert_eq!(table["view"], "table");
    assert_eq!(table["rows"].as_array().map(Vec::len), Some(20000));
    assert!(table["rows"].as_array().is_some_and(|rows| {
        rows.iter()
            .all(|row| row.as_array().map(Vec::len) == Some(4))
    }));
    let items = run("manyitems").await.data;
    assert_eq!(items["items"].as_array().map(Vec::len), Some(300));
    assert!(run("tree").await.data.get("view").is_none());
    assert_eq!(run("bad").await.data["view"], "table");
    assert_eq!(run("hostile").await.data["view"], "metrics");
    let _ = fs::remove_dir_all(root);
}

fn data(output: AnalysisOutput) -> serde_json::Value {
    match output {
        AnalysisOutput::Plugin(result) => {
            assert_eq!(result.state, AnalysisState::Ready);
            result.data
        }
        other => panic!("expected a plugin result, got {other:?}"),
    }
}

#[tokio::test]
async fn the_plugin_lists_its_results_and_answers_one_over_the_model_snapshot() {
    let (root, model) = ready_model("analysis").await;
    let analysis = plugin("ok", &model);
    assert_eq!(analysis.results(), ["refstats.report"]);
    let data = data(
        analysis
            .run(AnalysisRequest::new("refstats.report"))
            .await
            .expect("answer"),
    );
    assert!(data["entities"].as_u64().is_some_and(|count| count >= 2));
    assert_eq!(Path::new(data["root"].as_str().expect("root")), root);
    assert_eq!(data["changedPaths"], json!([]));
    assert!(data["base"].is_null());
    let snapshot = PathBuf::from(data["modelSnapshot"].as_str().expect("snapshot"));
    assert!(snapshot.starts_with(root.join(".fluid-coding/cache/model")));
    assert!(snapshot.is_file());
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_review_state_is_sent_when_present_and_omitted_when_absent() {
    use fluid_core::{ReviewState, ReviewStateFile, ReviewStatus, ReviewTotals};
    let (root, model) = ready_model("review-state").await;
    let analysis = plugin("ok", &model);
    let none = data(
        analysis
            .run(AnalysisRequest::new("refstats.report"))
            .await
            .expect("answer"),
    );
    assert!(none.get("reviewState").is_none());
    let review = ReviewState {
        revision: 3,
        totals: ReviewTotals {
            files: 1,
            viewed: 1,
            ..ReviewTotals::default()
        },
        files: vec![ReviewStateFile {
            path: "src/a.rs".into(),
            status: ReviewStatus::Viewed,
        }],
    };
    let sent = data(
        analysis
            .run(AnalysisRequest::new("refstats.report").with_review(Some(review)))
            .await
            .expect("answer"),
    );
    assert_eq!(
        sent["reviewState"],
        json!({
            "revision": 3,
            "totals": { "files": 1, "unviewed": 0, "viewed": 1, "skimmed": 0, "changed": 0 },
            "files": [{ "path": "src/a.rs", "status": "viewed" }],
        })
    );
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_snapshot_is_written_once_per_model_version_and_reused() {
    let (root, model) = ready_model("once").await;
    let first = match export(&model, None).await.expect("export") {
        Exported::Ready(export) => export,
        Exported::NotReady(_) => panic!("the model is ready"),
    };
    assert!(first.written);
    let stamp = fs::metadata(&first.snapshot)
        .and_then(|m| m.modified())
        .ok();
    // Calls through the adapter reuse the file: same path, same bytes written once.
    let analysis = plugin("ok", &model);
    for _ in 0..2 {
        let data = data(
            analysis
                .run(AnalysisRequest::new("refstats.report"))
                .await
                .expect("answer"),
        );
        assert_eq!(
            data["modelSnapshot"].as_str(),
            first.snapshot.to_str(),
            "one file per version"
        );
    }
    let again = match export(&model, None).await.expect("export") {
        Exported::Ready(export) => export,
        Exported::NotReady(_) => panic!("the model is ready"),
    };
    assert!(!again.written);
    assert_eq!(again.generation, first.generation);
    assert_eq!(
        fs::metadata(&again.snapshot)
            .and_then(|m| m.modified())
            .ok(),
        stamp
    );
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_new_model_version_gets_a_new_snapshot() {
    let (root, model) = ready_model("version").await;
    let first = match export(&model, None).await.expect("export") {
        Exported::Ready(export) => export,
        Exported::NotReady(_) => panic!("ready"),
    };
    fs::write(root.join("src/lib.rs"), "pub fn a() {}\npub fn c() {}\n").expect("edit");
    model.refresh().await.expect("refresh");
    let second = match export(&model, None).await.expect("export") {
        Exported::Ready(export) => export,
        Exported::NotReady(_) => panic!("ready"),
    };
    assert_ne!(first.generation, second.generation);
    assert!(second.written);
    assert_ne!(first.snapshot, second.snapshot);
    assert!(
        second.changed_paths.is_empty(),
        "a root outside git has no change set"
    );
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_model_that_is_not_ready_is_a_state_not_an_error() {
    let (root, model) = ready_model("state").await;
    let analysis = plugin("ok", &model);
    let waiting = plugin("ok", &Arc::new(ModelService::default()));
    match waiting
        .run(AnalysisRequest::new("refstats.report"))
        .await
        .expect("a state")
    {
        AnalysisOutput::Plugin(result) => {
            assert_eq!(result.state, AnalysisState::Failed);
            assert_eq!(result.data["code"], "no_project");
        }
        other => panic!("expected a plugin result, got {other:?}"),
    }
    drop(analysis);
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn refused_questions_and_plugin_failures_are_typed() {
    let (root, model) = ready_model("errors").await;
    let analysis = plugin("ok", &model);
    let unknown = analysis.run(AnalysisRequest::new("refstats.nope")).await;
    assert!(matches!(unknown, Err(AnalysisError::UnknownResult { .. })));
    // A base the checkout cannot diff against: the export fails with its own code.
    let against = analysis
        .run(AnalysisRequest::new("refstats.report").against(Some("main".into())))
        .await;
    assert!(
        matches!(
            &against,
            Err(AnalysisError::Internal {
                code: Some("model_export_failed"),
                ..
            })
        ),
        "{against:?}"
    );
    let crashed = plugin("crash", &model)
        .run(AnalysisRequest::new("refstats.report"))
        .await;
    match crashed {
        Err(AnalysisError::Internal {
            code: Some("process_crashed"),
            message,
        }) => assert!(message.contains("crashed on purpose"), "{message}"),
        other => panic!("expected a crash, got {other:?}"),
    }
    let _ = fs::remove_dir_all(root);
}
