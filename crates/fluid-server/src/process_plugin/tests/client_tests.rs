//! The client's limits and failures: each is a typed error and leaves no child process behind.

use std::time::Duration;

use serde_json::{Value, json};

use super::{assert_gone, manifest, pid_of, spec_of, temp_path};
use crate::process_plugin::{
    client::{call, call_blocking, call_limited},
    error::ProcessError,
    spec::ProcessSpec,
};

fn analysis_spec(mode: &str, pid_file: &std::path::Path, extra: Value) -> ProcessSpec {
    let pid_file = pid_file.to_string_lossy().into_owned();
    spec_of(&manifest(
        "refstats",
        "analysis",
        "ref_analysis.py",
        &[mode, &pid_file],
        extra,
        &[],
    ))
}

fn snapshot_params() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/contracts/process-plugin-model.json");
    json!({
        "result": "refstats.report", "root": "/r", "changedPaths": [],
        "modelSnapshot": path,
    })
}

/// Resolves once the plugin has written its pid (it is up, past interpreter start).
async fn wait_for(file: &std::path::Path) {
    while !std::fs::read_to_string(file).is_ok_and(|text| text.trim().parse::<u32>().is_ok()) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn run_mode(mode: &str, extra: Value) -> (Result<Value, ProcessError>, u32) {
    let pid_file = temp_path("pid");
    let spec = analysis_spec(mode, &pid_file, extra);
    let result = call(&spec, "analysis/run", snapshot_params(), &[]).await;
    let pid = pid_of(&pid_file);
    let _ = std::fs::remove_file(&pid_file);
    (result, pid)
}

#[tokio::test]
async fn a_good_plugin_answers_and_is_gone_afterwards() {
    let (result, pid) = run_mode("ok", json!({})).await;
    let value = result.expect("answer");
    assert_eq!(value["state"], "ready");
    assert_eq!(value["data"]["entities"], 2);
    assert_gone(pid);
}

#[tokio::test]
async fn a_plugin_that_never_answers_times_out_and_is_killed() {
    let started = std::time::Instant::now();
    // The timeout covers interpreter start too, so it is generous; the plugin sleeps for a minute.
    let (result, pid) = run_mode("slow", json!({ "timeoutMs": 3000 })).await;
    assert_eq!(result, Err(ProcessError::Timeout { millis: 3000 }));
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_gone(pid);
}

#[tokio::test]
async fn output_over_the_cap_is_refused_and_the_process_killed() {
    let (result, pid) = run_mode("huge", json!({ "maxOutputBytes": 2048 })).await;
    assert_eq!(result, Err(ProcessError::OutputTooLarge { limit: 2048 }));
    assert_gone(pid);
}

#[tokio::test]
async fn a_line_that_is_not_json_is_a_protocol_error() {
    let (result, pid) = run_mode("garbage", json!({})).await;
    match result {
        Err(ProcessError::Protocol { reason }) => assert!(reason.contains("not a JSON line")),
        other => panic!("expected a protocol error, got {other:?}"),
    }
    assert_gone(pid);
}

#[tokio::test]
async fn a_response_with_another_id_is_a_protocol_error() {
    let (result, pid) = run_mode("wrongid", json!({})).await;
    match result {
        Err(ProcessError::Protocol { reason }) => assert!(reason.contains("request 2")),
        other => panic!("expected a protocol error, got {other:?}"),
    }
    assert_gone(pid);
}

#[tokio::test]
async fn a_crashing_plugin_is_typed_with_its_stderr() {
    let (result, pid) = run_mode("crash", json!({})).await;
    match result {
        Err(ProcessError::Crashed { status, stderr }) => {
            assert!(status.contains('3'), "{status}");
            assert!(stderr.contains("crashed on purpose"), "{stderr}");
        }
        other => panic!("expected a crash, got {other:?}"),
    }
    assert_gone(pid);
}

#[tokio::test]
async fn a_handshake_mismatch_names_the_field_and_refuses_the_call() {
    for (mode, field) in [
        ("badversion", "protocolVersion"),
        ("badid", "id"),
        ("badkind", "kind"),
    ] {
        let (result, pid) = run_mode(mode, json!({})).await;
        match result {
            Err(ProcessError::Handshake { field: got, .. }) => assert_eq!(got, field, "{mode}"),
            other => panic!("{mode}: expected a handshake refusal, got {other:?}"),
        }
        assert_gone(pid);
    }
}

#[tokio::test]
async fn a_json_rpc_error_keeps_its_code() {
    let (result, pid) = run_mode("unknown", json!({})).await;
    let error = result.expect_err("error");
    assert!(error.is_method_not_found(), "{error:?}");
    assert_gone(pid);
}

#[tokio::test]
async fn a_program_that_is_missing_is_a_spawn_error() {
    let mut spec = analysis_spec("ok", &temp_path("unused"), json!({}));
    spec.program = "/definitely/not/here".into();
    let result = call(&spec, "analysis/results", json!({}), &[]).await;
    assert!(
        matches!(result, Err(ProcessError::Spawn { .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn dropping_the_call_kills_the_process() {
    let pid_file = temp_path("pid");
    let spec = analysis_spec("slow", &pid_file, json!({}));
    let mut pending = Box::pin(call(&spec, "analysis/run", snapshot_params(), &[]));
    // The caller gives up once the plugin is running and still working.
    tokio::select! {
        _ = pending.as_mut() => panic!("the plugin was supposed to still be running"),
        () = wait_for(&pid_file) => {}
    }
    drop(pending);
    assert_gone(pid_of(&pid_file));
    let _ = std::fs::remove_file(&pid_file);
}

#[tokio::test]
async fn a_call_that_finds_no_free_slot_answers_busy_without_starting_a_process() {
    let slots = tokio::sync::Semaphore::new(1);
    let pid_file = temp_path("pid");
    let spec = analysis_spec("slow", &pid_file, json!({ "timeoutMs": 2500 }));
    let blocked_marker = temp_path("pid");
    let waiting = analysis_spec("ok", &blocked_marker, json!({}));
    let first = call_limited(
        &slots,
        Duration::from_secs(1),
        &spec,
        "analysis/run",
        snapshot_params(),
        &[],
    );
    let second = async {
        wait_for(&pid_file).await;
        call_limited(
            &slots,
            Duration::from_millis(200),
            &waiting,
            "analysis/results",
            json!({}),
            &[],
        )
        .await
    };
    let (first, second) = tokio::join!(first, second);
    assert_eq!(first, Err(ProcessError::Timeout { millis: 2500 }));
    let busy = second.expect_err("busy");
    assert_eq!(busy.code(), "process_busy");
    assert!(!blocked_marker.exists(), "the busy call started nothing");
    assert_gone(pid_of(&pid_file));
}

#[test]
fn the_blocking_call_works_outside_and_inside_a_runtime() {
    let pid_file = temp_path("pid");
    let spec = analysis_spec("ok", &pid_file, json!({}));
    let outside = call_blocking(&spec, "analysis/results", json!({}), &[]);
    assert_eq!(outside, Ok(json!(["refstats.report"])));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let inside =
        runtime.block_on(async { call_blocking(&spec, "analysis/results", json!({}), &[]) });
    assert_eq!(inside, Ok(json!(["refstats.report"])));
    assert_gone(pid_of(&pid_file));
    let _ = std::fs::remove_file(&pid_file);
}
