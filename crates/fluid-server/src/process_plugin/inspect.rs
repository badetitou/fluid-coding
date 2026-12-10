//! `analysis/inspect` (ADR-0067 `entity.section`), shared by the process and WASM runtimes: the
//! request params, the answer, and the typed refusals. A section failure is that section's `failed`
//! answer, never an error of the endpoint.

use fluid_core::{
    AnalysisOutput, AnalysisState, InspectProblem, InspectSectionAnswer, InspectSectionRequest,
    InspectSectionState, PluginManifest,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::error::ProcessError;
use super::{export::ModelExport, message::tail};

/// The JSON-RPC method of the capability.
pub(crate) const METHOD: &str = "analysis/inspect";

/// Whether the manifest declares `request.section` for `request.kind`; else the answer to give.
pub(crate) fn check_declared(
    manifest: &PluginManifest,
    request: &InspectSectionRequest,
) -> Result<(), Box<InspectSectionAnswer>> {
    let declared = manifest
        .inspect
        .iter()
        .flat_map(|inspect| &inspect.sections);
    let known = declared
        .into_iter()
        .any(|decl| decl.id == request.section && decl.applies_to(&request.kind));
    if known {
        return Ok(());
    }
    Err(Box::new(InspectSectionAnswer::unsupported(
        "inspect_unsupported",
        format!(
            "section `{}` is not declared for this entity",
            request.section
        ),
    )))
}

/// A `failed` answer with a stable code.
pub(crate) fn failed(code: &str, message: impl Into<String>) -> InspectSectionAnswer {
    InspectSectionAnswer::refused(InspectSectionState::Failed, code, message)
}

/// The params of `analysis/inspect` except the snapshot, which each runtime adds its own way.
pub(crate) fn params(request: &InspectSectionRequest, export: &ModelExport) -> Value {
    json!({
        "section": request.section,
        "key": request.key,
        "kind": request.kind,
        "root": export.root,
        "generation": request.generation,
    })
}

/// Why the Model cannot serve this request: not ready, or rebuilt since the generation asked.
pub(crate) fn not_servable(
    request: &InspectSectionRequest,
    not_ready: Option<&AnalysisOutput>,
    export: Option<&ModelExport>,
) -> Option<InspectSectionAnswer> {
    if let Some(AnalysisOutput::Plugin(result)) = not_ready {
        let code = if result.state == AnalysisState::Indexing {
            "model_not_ready"
        } else {
            "model_failed"
        };
        return Some(failed(code, "the Model is not ready"));
    }
    export
        .filter(|export| export.generation != request.generation)
        .map(|_| failed("model_changed", "the Model was rebuilt"))
}

#[derive(Deserialize)]
struct Wire {
    state: InspectSectionState,
    #[serde(default)]
    data: Value,
}

/// `{ state, data }` to an answer. For `failed` and `unsupported`, `data` may carry `{ code, message }`.
pub(crate) fn parse(reply: Value) -> Result<InspectSectionAnswer, ProcessError> {
    let wire: Wire = serde_json::from_value(reply).map_err(|error| ProcessError::BadResult {
        message: format!("`analysis/inspect` must answer {{ state, data }}: {error}"),
    })?;
    if wire.state == InspectSectionState::Ready {
        return Ok(InspectSectionAnswer::ready(wire.data));
    }
    let text = |field: &str| wire.data.get(field).and_then(Value::as_str);
    let code = text("code").unwrap_or("inspect_failed").to_string();
    let message = tail(text("message").unwrap_or("the plugin gave no reason"), 400);
    Ok(InspectSectionAnswer {
        state: wire.state,
        problem: Some(InspectProblem { code, message }),
        data: Value::Null,
    })
}

/// A call that failed, as the section's `failed` answer; logged at `warn`.
pub(crate) fn from_error(plugin: &str, error: &ProcessError) -> InspectSectionAnswer {
    if error.is_method_not_found() {
        return InspectSectionAnswer::unsupported(
            "inspect_unsupported",
            "the plugin does not answer `analysis/inspect`",
        );
    }
    tracing::warn!(plugin, code = error.code(), %error, "inspect section failed");
    failed(error.code(), format!("{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_becomes_ready_or_a_typed_refusal() {
        let ready = parse(json!({ "state": "ready", "data": { "view": "metrics" } })).expect("ok");
        assert_eq!(ready.state, InspectSectionState::Ready);
        let refused = parse(json!({ "state": "failed", "data": { "code": "x", "message": "m" } }))
            .expect("ok");
        assert_eq!(refused.problem.expect("problem").code, "x");
        assert_eq!(refused.data, Value::Null);
        assert!(parse(json!({ "state": "indexing" })).is_err());
        assert!(parse(json!("nope")).is_err());
    }
}
