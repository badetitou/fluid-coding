//! `GET /api/inspect?key=<entity key>`: what the kernel and its plugins know about one Model entity
//! (ADR-0067). A missing key is a typed 404 `entity_not_found`; a Model that is not ready answers 409
//! `model_indexing` or 503 `model_failed` at once, never waiting for a build.

use axum::{
    Json,
    extract::{Query, State},
};
use fluid_core::InspectResponse;
use serde::Deserialize;

use crate::{AppState, error::ApiError, inspect_service};

#[derive(Deserialize)]
pub(crate) struct InspectQuery {
    key: String,
}

pub(crate) async fn inspect(
    State(state): State<AppState>,
    Query(query): Query<InspectQuery>,
) -> Result<Json<InspectResponse>, ApiError> {
    let response = inspect_service::inspect(&state, &query.key).await?;
    Ok(Json(response.as_ref().clone()))
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::Arc, time::Duration};

    use crate::{
        model_service::Snapshot,
        routes::test_support::{app_for, get, get_on, state},
    };
    use axum::http::StatusCode;
    use fluid_index::GitWorkspace;

    #[tokio::test]
    async fn without_a_ready_model_the_route_answers_a_typed_error_at_once() {
        let (status, json) = get("/api/inspect?key=rust:a::b").await;
        assert_ne!(status, StatusCode::OK);
        assert!(json["code"].is_string(), "{json}");
    }

    fn encode(key: &str) -> String {
        key.bytes()
            .map(|byte| match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' => (byte as char).to_string(),
                _ => format!("%{byte:02X}"),
            })
            .collect()
    }

    #[tokio::test]
    async fn a_ready_model_answers_the_header_and_both_built_in_sections() {
        let root = std::env::temp_dir().join(format!("fluid-inspect-route-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).expect("dirs");
        fs::write(
            root.join("src/a.ts"),
            "export class Alpha {\n  run(): void { new Beta().go(); }\n}\nexport class Beta {\n  go(): void {}\n}\n",
        )
        .expect("a.ts");
        let state = state();
        state
            .inner
            .model
            .activate(root.clone(), Arc::new(GitWorkspace))
            .await;
        let index = loop {
            if let Snapshot::Ready { index, .. } = state.inner.model.snapshot().await {
                break index;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        };
        let key = index
            .lock()
            .expect("lock")
            .model()
            .entities()
            .find(|entity| entity.name() == "go")
            .map(|entity| entity.key().to_string())
            .expect("entity go");
        let app = app_for(&state);

        let (status, json) = get_on(&app, &format!("/api/inspect?key={}", encode(&key))).await;
        assert_eq!(status, StatusCode::OK, "{json}");
        assert_eq!(json["header"]["name"], "go");
        assert_eq!(json["header"]["file"], "src/a.ts");
        let sections = json["sections"].as_array().expect("sections");
        let ids: Vec<_> = sections
            .iter()
            .map(|s| (s["source"].as_str(), s["id"].as_str()))
            .collect();
        assert_eq!(
            ids,
            [
                (Some("model"), Some("edges")),
                (Some("structure"), Some("placement"))
            ]
        );
        assert_eq!(sections[0]["state"], "ready");
        assert_eq!(sections[0]["data"]["view"], "table");
        assert_ne!(
            sections[1]["state"], "ready",
            "no rules place this entity: a section state, not an error"
        );
        assert!(sections[1]["problem"]["code"].is_string());

        let (status, json) = get_on(&app, "/api/inspect?key=nope").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(json["code"], "entity_not_found");
        fs::remove_dir_all(root).expect("cleanup");
    }
}
