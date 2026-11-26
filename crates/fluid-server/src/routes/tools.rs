//! `GET /api/tools`: the tool descriptors the server actually backs with a route.
//! The catalogue itself is pure data in `fluid-core`; this module only publishes it.

use axum::Json;
use fluid_core::{TOOL_CATALOG, ToolDescriptor};

pub(crate) async fn catalog() -> Json<Vec<ToolDescriptor>> {
    Json(TOOL_CATALOG.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::test_support::get;
    use axum::http::StatusCode;
    use serde_json::Value;

    const FIXTURE: &str = include_str!("../../../../fixtures/contracts/tools.json");

    #[tokio::test]
    async fn serves_the_core_catalogue_on_the_wire() {
        let (status, body) = get("/api/tools").await;
        assert_eq!(status, StatusCode::OK);
        let expected: Value = serde_json::from_str(FIXTURE).expect("fixture json");
        assert_eq!(body, expected);
    }

    #[tokio::test]
    async fn descriptors_use_camel_case_keys_and_honest_access() {
        let (status, body) = get("/api/tools").await;
        assert_eq!(status, StatusCode::OK);
        let tools = body.as_array().expect("tools array");
        assert_eq!(tools.len(), TOOL_CATALOG.len());
        for tool in tools {
            let mut keys: Vec<&str> = tool
                .as_object()
                .expect("tool object")
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort_unstable();
            assert_eq!(keys, ["access", "name", "params", "summary"]);
        }
        let write_names: Vec<&str> = tools
            .iter()
            .filter(|tool| tool["access"] == "write")
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert_eq!(write_names, ["upsert_tag", "propose_patch"]);
    }
}
