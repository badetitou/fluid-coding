//! Reference Analysis plugin as a WASM module (docs/contracts/wasm-plugins.md).
//!
//! Plugin id `refwasm`, kind `analysis`, one result `refwasm.report`: how many entities and relations
//! the inline Model snapshot holds, plus what the kernel handed over. It answers the messages of
//! the process contract (`initialize`, `analysis/results`, `analysis/run`, `analysis/inspect`) and logs through the one
//! import a module may have, `fluid.log`. Written from the contract, not from the kernel's code.

use std::collections::BTreeMap;

use serde_json::{Value, json};

const ID: &str = "refwasm";

#[link(wasm_import_module = "fluid")]
unsafe extern "C" {
    #[link_name = "log"]
    fn host_log(ptr: *const u8, len: i32);
}

fn log(message: &str) {
    // SAFETY: the host reads `len` bytes at `ptr` from this module's memory during the call.
    unsafe { host_log(message.as_ptr(), message.len() as i32) }
}

/// A buffer of `len` bytes the host can write into. The capacity is exactly `len`, so `fluid_free`
/// can give it back with the same number.
#[unsafe(no_mangle)]
pub extern "C" fn fluid_alloc(len: i32) -> i32 {
    let buffer = vec![0u8; len.max(0) as usize].into_boxed_slice();
    Box::into_raw(buffer) as *mut u8 as i32
}

/// # Safety
/// `ptr` and `len` come from `fluid_alloc` or from a `fluid_call` answer, and are freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fluid_free(ptr: i32, len: i32) {
    // SAFETY: see above; the buffer was a boxed slice of exactly `len` bytes.
    drop(unsafe { Vec::from_raw_parts(ptr as *mut u8, len as usize, len as usize) });
}

/// One JSON-RPC request in, one response out, as `ptr << 32 | len`.
///
/// # Safety
/// `ptr` and `len` describe a buffer the host got from `fluid_alloc` and filled.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fluid_call(ptr: i32, len: i32) -> i64 {
    // SAFETY: the host wrote `len` bytes at `ptr` and keeps them until this call returns.
    let request = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    let answer = answer(request).to_string().into_bytes().into_boxed_slice();
    let len = answer.len() as u64;
    let ptr = Box::into_raw(answer) as *mut u8 as u64;
    ((ptr << 32) | len) as i64
}

fn answer(request: &[u8]) -> Value {
    let Ok(message) = serde_json::from_slice::<Value>(request) else {
        return failure(Value::Null, -32700, "parse error");
    };
    let id = message["id"].clone();
    let params = &message["params"];
    match message["method"].as_str() {
        Some("initialize") => success(
            id,
            json!({ "protocolVersion": 1, "id": ID, "kind": "analysis" }),
        ),
        Some("analysis/results") => success(id, json!([format!("{ID}.report")])),
        Some("analysis/run") => success(id, report(params)),
        Some("analysis/inspect") => success(id, inspect(params)),
        _ => failure(id, -32601, "method not found"),
    }
}

fn report(params: &Value) -> Value {
    let count = |name: &str| params["modelSnapshot"][name].as_array().map_or(0, Vec::len);
    log(&format!(
        "analysis/run {}: {} entities",
        params["result"],
        count("entities")
    ));
    let mut answer = json!({
        "state": "ready",
        "data": {
            // The `table` display shape of docs/contracts/process-plugins.md: the web draws it
            // as a table; the keys below stay for callers that read the data themselves.
            "view": "table",
            "columns": ["Kind", "Entities"],
            "rows": kind_rows(&params["modelSnapshot"]["entities"]),
            "result": params["result"],
            "entities": count("entities"),
            "relations": count("relations"),
            "root": params["root"],
            "base": params.get("base"),
            "changedPaths": params["changedPaths"],
        },
    });
    // The read-only review state of the kernel, echoed back only when it was sent.
    if let Some(review) = params.get("reviewState") {
        answer["data"]["reviewState"] = review.clone();
    }
    answer
}

/// The entity section `kinds`: the entity's kind, and how many entities of that kind the Model holds.
fn inspect(params: &Value) -> Value {
    let kind = params["kind"].as_str().unwrap_or("unknown");
    let same = params["modelSnapshot"]["entities"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entity| entity["kind"].as_str() == Some(kind))
        .count();
    log(&format!("analysis/inspect {}: {kind}", params["section"]));
    json!({
        "state": "ready",
        "data": { "view": "metrics", "items": [
            { "label": "Key", "value": params["key"] },
            { "label": "Kind", "value": kind },
            { "label": "Entities of this kind", "value": same },
            { "label": "Section", "value": params["section"] },
            { "label": "Generation", "value": params["generation"] },
        ] },
    })
}

/// One `[kind, count]` row per entity kind, the most common first, ties by name.
fn kind_rows(entities: &Value) -> Vec<Value> {
    let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
    for entity in entities.as_array().into_iter().flatten() {
        *counts.entry(entity["kind"].as_str().unwrap_or("unknown")).or_insert(0) += 1;
    }
    let mut rows: Vec<(&str, u64)> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    rows.into_iter().map(|(kind, count)| json!([kind, count])).collect()
}

fn success(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn failure(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}
