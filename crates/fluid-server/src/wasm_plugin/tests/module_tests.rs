//! `WasmModule` on its own: the ABI, every limit and every refusal, against scripted WAT modules.

use std::{fs, time::Instant};

use fluid_core::{ESCAPES_PLUGIN_DIR, PluginManifest};
use serde_json::{Value, json};

use super::{Run, manifest, plugin_dir, ref_module, scripted, spec};
use crate::{
    agents::LINK_ESCAPES_PLUGIN_DIR,
    process_plugin::message::{CALL_ID, HANDSHAKE_ID, request_bytes},
    wasm_plugin::{error::WasmError, module::WasmModule, spec::WasmSpec},
};

fn load(bytes: &[u8], config: Value) -> Result<WasmModule, WasmError> {
    let dir = plugin_dir("module", bytes);
    let loaded = WasmModule::load(&spec("wasmt", &dir, config));
    let _ = fs::remove_dir_all(dir);
    loaded
}

fn run_call(module: &WasmModule, params: Value) -> Result<Value, WasmError> {
    let bytes = request_bytes(CALL_ID, "analysis/run", &params).expect("request");
    module.rpc(CALL_ID, &bytes, module.limits())
}

/// The error code of `analysis/run` on a scripted module under `config`.
fn failure(run: &Run, pages: u32, config: Value) -> &'static str {
    let module = load(&scripted("wasmt", run, "", pages), config).expect("loads");
    run_call(&module, json!({})).expect_err("fails").code()
}

#[test]
fn the_reference_module_answers_the_three_messages() {
    // The checked-in file is not named `plugin.wasm`: load it through its own entry.
    let mut manifest: PluginManifest = manifest("refwasm", json!({}));
    manifest.entry = "ref_analysis.wasm".into();
    let spec = WasmSpec::from_manifest(&manifest, ref_module().parent()).expect("spec");
    let module =
        WasmModule::load(&spec).expect("the reference module loads (it imports fluid.log)");
    let hello = request_bytes(
        HANDSHAKE_ID,
        "initialize",
        &json!({ "protocolVersion": 1, "id": "refwasm", "kind": "analysis" }),
    )
    .expect("request");
    let reply = module
        .rpc(HANDSHAKE_ID, &hello, module.limits())
        .expect("handshake");
    assert_eq!(reply["id"], "refwasm");
    let listed = request_bytes(CALL_ID, "analysis/results", &json!({})).expect("request");
    let reply = module
        .rpc(CALL_ID, &listed, module.limits())
        .expect("results");
    assert_eq!(reply, json!(["refwasm.report"]));
    let unknown = request_bytes(CALL_ID, "nope", &json!({})).expect("request");
    let refused = module
        .rpc(CALL_ID, &unknown, module.limits())
        .expect_err("no method");
    assert_eq!(refused.code(), "process_rpc_error");
    // Every call is a fresh instance: the same module answers again.
    assert!(module.rpc(CALL_ID, &listed, module.limits()).is_ok());
}

#[test]
fn a_scripted_module_follows_the_abi() {
    let module = load(&scripted("wasmt", &Run::Ok, "", 40), json!({})).expect("loads");
    let reply = run_call(&module, json!({ "result": "wasmt.report" })).expect("answer");
    assert_eq!(reply["data"]["hello"], "wasm");
}

#[test]
fn each_limit_has_its_own_typed_error() {
    let fuel = json!({ "fuel": 1_000_000 });
    assert_eq!(failure(&Run::Spin, 40, fuel), "wasm_fuel");
    let started = Instant::now();
    let deadline = json!({ "fuel": 100_000_000_000u64, "timeoutMs": 100 });
    assert_eq!(failure(&Run::Spin, 40, deadline), "wasm_timeout");
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    let memory = json!({ "maxMemoryBytes": 4 * 1024 * 1024 });
    assert_eq!(failure(&Run::Grow, 40, memory), "wasm_memory");
    // A module that declares more memory than the cap is refused when it starts.
    let small = json!({ "maxMemoryBytes": 1024 * 1024 });
    assert_eq!(failure(&Run::Ok, 100, small), "wasm_memory");
    let output = json!({ "maxOutputBytes": 1024 });
    assert_eq!(failure(&Run::Big, 40, output), "wasm_output");
    assert_eq!(failure(&Run::Trap, 40, json!({})), "wasm_trap");
    assert_eq!(failure(&Run::Wild, 40, json!({})), "wasm_abi");
}

#[test]
fn a_request_over_the_input_cap_is_refused_before_the_module_runs() {
    let module = load(
        &scripted("wasmt", &Run::Ok, "", 40),
        json!({ "maxInputBytes": 1024 }),
    )
    .expect("loads");
    let big = "x".repeat(2000);
    let error = run_call(&module, json!({ "blob": big })).expect_err("too large");
    assert_eq!(error.code(), "wasm_input");
}

#[test]
fn a_module_that_breaks_the_abi_is_a_typed_error() {
    let no_exports = wat::parse_str(r#"(module (memory (export "memory") 1))"#).expect("wat");
    let module = load(&no_exports, json!({})).expect("it compiles");
    let error = run_call(&module, json!({})).expect_err("no fluid_alloc");
    assert_eq!(error.code(), "wasm_abi");
    assert!(error.to_string().contains("fluid_alloc"), "{error}");
}

#[test]
fn only_the_log_import_is_allowed() {
    let log = r#"(import "fluid" "log" (func (param i32 i32)))"#;
    assert!(load(&scripted("wasmt", &Run::Ok, log, 40), json!({})).is_ok());
    let refused = [
        r#"(import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))"#,
        r#"(import "env" "now" (func (result i64)))"#,
        r#"(import "fluid" "read_file" (func (param i32 i32)))"#,
        r#"(import "fluid" "log" (func (param i32)))"#,
        r#"(import "fluid" "log" (func (param i32 i32) (result i32)))"#,
        r#"(import "fluid" "log" (memory 1))"#,
    ];
    for import in refused {
        let error = load(&scripted("wasmt", &Run::Ok, import, 40), json!({})).err();
        let Some(WasmError::Module { reason }) = error else {
            panic!("`{import}` must be refused, got {error:?}");
        };
        assert!(reason.contains("only `fluid.log"), "{reason}");
    }
}

#[test]
fn a_file_that_is_not_a_module_is_refused_with_a_reason() {
    let error = load(b"not wasm at all", json!({})).err().expect("refused");
    assert_eq!(error.code(), "wasm_module");
    assert!(error.to_string().contains("does not compile"), "{error}");
    let missing = WasmModule::load(&spec(
        "wasmt",
        &std::env::temp_dir().join("absent-dir"),
        json!({}),
    ));
    assert!(missing.is_err_and(|error| error.to_string().contains("cannot read")));
}

#[test]
fn an_entry_must_be_a_wasm_file_inside_the_plugin_directory() {
    let dir = plugin_dir("entries", b"");
    let with = |entry: &str| {
        let mut manifest = manifest("wasmt", json!({}));
        manifest.entry = entry.into();
        WasmSpec::from_manifest(&manifest, Some(&dir))
    };
    assert!(with("plugin.wasm").is_ok());
    assert!(with("bin/plugin.WASM").is_ok());
    assert!(with("").is_err_and(|reason| reason.contains("needs an `entry`")));
    assert!(with("plugin.so").is_err_and(|reason| reason.contains("`.wasm`")));
    assert!(with("my plugin.wasm").is_err());
    assert_eq!(with("../x.wasm").err().as_deref(), Some(ESCAPES_PLUGIN_DIR));
    assert_eq!(
        with("/etc/x.wasm").err().as_deref(),
        Some(ESCAPES_PLUGIN_DIR)
    );
    assert!(WasmSpec::from_manifest(&manifest("wasmt", json!({})), None).is_err());
    let _ = fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn a_symlink_out_of_the_plugin_directory_is_refused() {
    let dir = plugin_dir("link", b"");
    let outside = plugin_dir("outside", b"x");
    fs::remove_file(dir.join("plugin.wasm")).expect("remove");
    std::os::unix::fs::symlink(outside.join("plugin.wasm"), dir.join("plugin.wasm")).expect("link");
    let refused = WasmSpec::from_manifest(&manifest("wasmt", json!({})), Some(&dir)).err();
    assert_eq!(
        refused.as_deref(),
        Some(
            LINK_ESCAPES_PLUGIN_DIR
                .replace("its command", "its entry")
                .as_str()
        )
    );
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(outside);
}

#[test]
fn limits_are_clamped_to_their_bounds() {
    use crate::wasm_plugin::spec::WasmLimits;
    let low = WasmLimits::from_config(
        &json!({ "fuel": 0, "timeoutMs": 1, "maxMemoryBytes": 1, "maxOutputBytes": 1 }),
    );
    assert_eq!((low.fuel, low.timeout.as_millis()), (1, 50));
    assert_eq!((low.memory, low.max_output), (1024 * 1024, 1024));
    let high =
        WasmLimits::from_config(&json!({ "timeoutMs": u64::MAX, "maxInputBytes": u64::MAX }));
    assert_eq!(high.timeout.as_millis(), 600_000);
    assert_eq!(high.max_input, 256 * 1024 * 1024);
    assert_eq!(
        WasmLimits::from_config(&json!({}))
            .probe()
            .timeout
            .as_secs(),
        5
    );
}
