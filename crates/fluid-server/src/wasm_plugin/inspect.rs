//! `analysis/inspect` for a module (ADR-0067): the same params as the process runtime, with the Model
//! snapshot inline, over the same bounded call as `analysis/run`. A failure is the section's `failed`.

use fluid_core::{InspectSectionAnswer, InspectSectionRequest};
use serde::Serialize;
use serde_json::{Value, value::RawValue};

use super::{analysis::WasmAnalysis, error::WasmError};
use crate::process_plugin::{
    export::{Exported, export},
    inspect,
    message::{CALL_ID, request_bytes},
};

#[derive(Serialize)]
struct Params<'a> {
    #[serde(flatten)]
    base: &'a Value,
    #[serde(rename = "modelSnapshot")]
    model_snapshot: &'a RawValue,
}

pub(super) async fn section(
    plugin: &WasmAnalysis,
    request: InspectSectionRequest,
) -> InspectSectionAnswer {
    if let Err(answer) = inspect::check_declared(&plugin.manifest, &request) {
        return *answer;
    }
    let exported = match export(&plugin.model, None).await {
        Ok(exported) => exported,
        Err(error) => return inspect::failed("model_export_failed", error.to_string()),
    };
    let (not_ready, ready) = match &exported {
        Exported::Ready(export) => (None, Some(export)),
        Exported::NotReady(output) => (Some(output), None),
    };
    if let Some(answer) = inspect::not_servable(&request, not_ready, ready) {
        return answer;
    }
    let Some(export) = ready else {
        return inspect::failed("model_not_ready", "the Model is not ready");
    };
    let snapshot = match tokio::fs::read(&export.snapshot).await {
        Ok(bytes) => String::from_utf8(bytes)
            .ok()
            .and_then(|text| RawValue::from_string(text).ok()),
        Err(_) => None,
    };
    let Some(snapshot) = snapshot else {
        return inspect::failed("model_export_failed", "cannot read the model snapshot");
    };
    let base = inspect::params(&request, export);
    let params = Params {
        base: &base,
        model_snapshot: &snapshot,
    };
    let bytes = match request_bytes(CALL_ID, inspect::METHOD, &params) {
        Ok(bytes) => bytes,
        Err(error) => return inspect::from_error(&plugin.manifest.id, &error),
    };
    let reply = match plugin.invoke(bytes).await {
        Ok(reply) => reply,
        Err(error) => return from_wasm(plugin, &error),
    };
    inspect::parse(reply).unwrap_or_else(|error| inspect::from_error(&plugin.manifest.id, &error))
}

fn from_wasm(plugin: &WasmAnalysis, error: &WasmError) -> InspectSectionAnswer {
    match error {
        WasmError::Message(inner) => inspect::from_error(&plugin.manifest.id, inner),
        other => {
            tracing::warn!(plugin = %plugin.manifest.id, code = other.code(), %other, "inspect section failed");
            inspect::failed(other.code(), other.to_string())
        }
    }
}
