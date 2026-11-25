//! Coarse WebAssembly facade. The worker owns one instance; calls cross the boundary once and return
//! JSON, never per-cell getters.

use fluid_core::{
    CodeGraph, ImpactRequest, MatrixSpec, analyze_impact, build_matrix, find_orphans, tag_id_for,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn contract_version() -> u32 {
    fluid_core::CONTRACT_VERSION
}

#[wasm_bindgen]
pub fn build_matrix_json(
    graph_json: &str,
    spec_json: &str,
    generation: &str,
) -> Result<String, JsError> {
    let graph: CodeGraph = serde_json::from_str(graph_json).map_err(to_js_error)?;
    let spec: MatrixSpec = serde_json::from_str(spec_json).map_err(to_js_error)?;
    let matrix = build_matrix(&graph, &spec, generation);
    serde_json::to_string(&matrix).map_err(to_js_error)
}

#[wasm_bindgen]
pub fn analyze_impact_json(
    graph_json: &str,
    spec_json: &str,
    request_json: &str,
) -> Result<String, JsError> {
    let graph: CodeGraph = serde_json::from_str(graph_json).map_err(to_js_error)?;
    let spec: MatrixSpec = serde_json::from_str(spec_json).map_err(to_js_error)?;
    let request: ImpactRequest = serde_json::from_str(request_json).map_err(to_js_error)?;
    let impact = analyze_impact(&graph, &spec, &request);
    serde_json::to_string(&impact).map_err(to_js_error)
}

#[wasm_bindgen]
pub fn find_orphans_json(tags_json: &str, known_keys_json: &str) -> Result<String, JsError> {
    let tags: Vec<fluid_core::TagAssignment> =
        serde_json::from_str(tags_json).map_err(to_js_error)?;
    let keys: Vec<String> = serde_json::from_str(known_keys_json).map_err(to_js_error)?;
    let known: std::collections::HashSet<String> = keys.into_iter().collect();
    let orphans = find_orphans(&tags, &known);
    serde_json::to_string(&orphans).map_err(to_js_error)
}

#[wasm_bindgen]
pub fn tag_id(key: &str, name: &str) -> String {
    tag_id_for(key, name)
}

fn to_js_error(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_facade_returns_json() {
        let graph = r#"{"entities":[{"key":"k","kind":"class","name":"K"}],"relations":[]}"#;
        let spec = r#"{"layers":[{"id":"business","label":"business","order":1}],"domains":["tags"],"assignments":[{"key":"k","layer":"business","domain":"tags"}]}"#;
        let json = build_matrix_json(graph, spec, "g1").expect("matrix");
        assert!(json.contains("\"business:tags\""));
    }
}
