//! Tests of the WASM runtime: the checked-in reference module (`fixtures/wasm/ref-analysis`, rebuilt
//! with `bash fixtures/wasm/build.sh`) and small hand-written WAT modules for every limit and refusal.

mod analysis_tests;
mod inspect_tests;
mod module_tests;
mod route_tests;

use std::{
    fs,
    path::{Path, PathBuf},
};

use fluid_core::PluginManifest;
use serde_json::json;

use super::spec::WasmSpec;

/// The reference module, as cargo wrote it.
pub(super) fn ref_module() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../fixtures/wasm/ref-analysis/build/wasm32-unknown-unknown/release/ref_analysis.wasm",
    )
}

fn quoted(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// What a scripted module does when `analysis/run` arrives.
pub(super) enum Run {
    /// Answers `{ state: ready, data: { hello: wasm } }`.
    Ok,
    /// `(loop (br 0))`: never ends.
    Spin,
    /// Grows its memory until refused, then traps.
    Grow,
    /// Answers a length of 5000 bytes.
    Big,
    /// `unreachable`.
    Trap,
    /// Answers a pointer past the end of its memory.
    Wild,
}

const RUN: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"state":"ready","data":{"hello":"wasm"}}}"#;

fn answer(ptr: usize, len: usize) -> String {
    format!("(return (i64.or (i64.shl (i64.const {ptr}) (i64.const 32)) (i64.const {len})))")
}

/// A module for plugin `id` that follows the ABI: `initialize` and `analysis/results` answer from
/// static data, `analysis/run` does `run`. The two methods are told apart by bytes of the request:
/// `"id":1` for `initialize` and the `u` of `analysis/run`.
pub(super) fn scripted(id: &str, run: &Run, imports: &str, memory_pages: u32) -> Vec<u8> {
    let handshake = format!(
        r#"{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":1,"id":"{id}","kind":"analysis"}}}}"#
    );
    let results = format!(r#"{{"jsonrpc":"2.0","id":2,"result":["{id}.report"]}}"#);
    let run_body = match run {
        Run::Ok => answer(512, RUN.len()),
        Run::Spin => "(loop $spin (br $spin))".into(),
        Run::Grow => "(loop $grow (if (i32.ne (memory.grow (i32.const 1000)) (i32.const -1)) \
                      (then (br $grow)))) (unreachable)"
            .into(),
        Run::Big => answer(0, 5000),
        Run::Trap => "(unreachable)".into(),
        Run::Wild => answer(0xFFFF_FF00, 10),
    };
    let wat = format!(
        r#"(module
  {imports}
  (memory (export "memory") {memory_pages})
  (data (i32.const 0) "{handshake}")
  (data (i32.const 256) "{results}")
  (data (i32.const 512) "{run}")
  (global $bump (mut i32) (i32.const 4096))
  (func (export "fluid_alloc") (param $n i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $bump))
    (global.set $bump (i32.add (global.get $bump) (local.get $n)))
    (local.get $p))
  (func (export "fluid_free") (param i32 i32))
  (func (export "fluid_call") (param $ptr i32) (param $len i32) (result i64)
    (if (i32.eq (i32.load8_u (i32.add (local.get $ptr) (i32.const 22))) (i32.const 49))
      (then {handshake_answer}))
    (if (i32.eq (i32.load8_u (i32.add (local.get $ptr) (i32.const 44))) (i32.const 117))
      (then {run_body}))
    {results_answer}))"#,
        handshake = quoted(&handshake),
        results = quoted(&results),
        run = quoted(RUN),
        handshake_answer = answer(0, handshake.len()),
        results_answer = answer(256, results.len()),
    );
    wat::parse_str(&wat).expect("the WAT assembles")
}

/// `bytes` as the module file of a fresh plugin directory; returns the directory.
pub(super) fn plugin_dir(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = crate::process_plugin::tests::temp_path(name);
    fs::create_dir_all(&dir).expect("plugin dir");
    fs::write(dir.join("plugin.wasm"), bytes).expect("module");
    dir
}

pub(super) fn manifest(id: &str, config: serde_json::Value) -> PluginManifest {
    serde_json::from_value(json!({
        "id": id, "label": id, "kind": "analysis", "version": "1.0.0", "runtime": "wasm",
        "entry": "plugin.wasm", "permissions": ["workspace:read"], "config": config,
    }))
    .expect("manifest")
}

/// Writes `.fluid/plugins/<id>/` of a project: its `plugin.json` and its module.
pub(super) fn install(root: &Path, id: &str, config: serde_json::Value, module: &[u8]) {
    let dir = root.join(".fluid/plugins").join(id);
    fs::create_dir_all(&dir).expect("plugin dir");
    fs::write(dir.join("plugin.wasm"), module).expect("module");
    let manifest = json!({
        "id": id, "label": id, "kind": "analysis", "version": "1.0.0", "runtime": "wasm",
        "entry": "plugin.wasm", "permissions": ["workspace:read"], "config": config,
    });
    fs::write(dir.join("plugin.json"), manifest.to_string()).expect("manifest");
}

pub(super) fn spec(id: &str, dir: &Path, config: serde_json::Value) -> WasmSpec {
    WasmSpec::from_manifest(&manifest(id, config), Some(dir)).expect("spec")
}
