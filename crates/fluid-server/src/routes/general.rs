use axum::{
    Json,
    extract::{Path, Query, State},
};
use fluid_core::{CodeGraph, CodeMatrix, Direction, Impact, TagAssignment, TagStatus};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{AppState, error::ApiError};

pub(crate) async fn health(State(state): State<AppState>) -> Json<Value> {
    let workspace = state.workspace().await;
    let tags = workspace.tags.read().await;
    let projects = state.inner.projects.read().await;
    let active = projects.active();
    Json(json!({
        "status": "ok",
        "service": "fluid-server",
        "version": env!("CARGO_PKG_VERSION"),
        "contract": fluid_core::CONTRACT_VERSION,
        "projectId": active.as_ref().map(|project| &project.id),
        "activeRepo": active.as_ref().map(|project| &project.active_repo),
        "projectCount": projects.list().len(),
        "dataSource": workspace.data_source,
        "warnings": workspace.warnings,
        "generation": workspace.generation,
        "symbols": workspace.graph.entities.len(),
        "cells": workspace.matrix.cells.len(),
        "layers": workspace.spec.layers.len(),
        "domains": workspace.spec.domains.len(),
        "tags": tags.len(),
        "tasks": workspace.tasks.read().await.len(),
        "changedFiles": workspace.changed_files,
    }))
}

pub(crate) async fn matrix(State(state): State<AppState>) -> Json<CodeMatrix> {
    Json(state.workspace().await.matrix.clone())
}

pub(crate) async fn impact(State(state): State<AppState>) -> Json<Impact> {
    Json(state.workspace().await.impact.clone())
}

pub(crate) async fn graph(State(state): State<AppState>) -> Json<CodeGraph> {
    Json(state.workspace().await.graph.clone())
}

pub(crate) async fn entity(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let workspace = state.workspace().await;
    let entity = workspace
        .graph
        .entity(&key)
        .ok_or_else(|| ApiError::not_found("entity not found"))?;
    let tags = workspace.tags.read().await;
    let tag = tags.get(&key);
    Ok(Json(json!({
        "entity": entity,
        "tags": tag.map(|tag| &tag.tags),
        "note": tag.and_then(|tag| tag.note.as_deref()),
        "status": tag.map(|tag| tag.status),
    })))
}

pub(crate) async fn relations(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Query(query): Query<RelationsQuery>,
) -> Result<Json<Value>, ApiError> {
    let direction = match query.direction.as_deref() {
        None | Some("outgoing") => Direction::Outgoing,
        Some("incoming") => Direction::Incoming,
        Some(other) => {
            return Err(ApiError::bad_request(format!(
                "unknown direction `{other}`; expected `incoming` or `outgoing`"
            )));
        }
    };
    let workspace = state.workspace().await;
    let relations = workspace.graph.relations_of(&key, direction);
    Ok(Json(json!({ "relations": relations })))
}

#[derive(Deserialize)]
pub(crate) struct RelationsQuery {
    direction: Option<String>,
}

pub(crate) async fn tags(State(state): State<AppState>) -> Json<Vec<TagAssignment>> {
    let workspace = state.workspace().await;
    let tags = workspace.tags.read().await;
    Json(tags.values().cloned().collect())
}

pub(crate) async fn upsert_tag(
    State(state): State<AppState>,
    Json(mut tag): Json<TagAssignment>,
) -> Result<Json<TagAssignment>, ApiError> {
    tag.validate()?;
    if tag.id.trim().is_empty() {
        tag.id = fluid_core::tag_id_for(&tag.target.key, &tag.target.name);
    }
    if tag.status == TagStatus::Rejected {
        return Err(ApiError::bad_request("cannot store a rejected tag"));
    }
    let workspace = state.workspace().await;
    let mut tags = workspace.tags.write().await;
    tags.upsert(tag.clone());
    Ok(Json(tag))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::test_support::{app, get};
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode, header};
    use tower::ServiceExt;

    const TAG_KEY: &str = "src/tags/TagStore.ts#TagStore";
    const TAG_PATH: &str = "src%2Ftags%2FTagStore.ts%23TagStore";

    #[tokio::test]
    async fn health_reports_generation_and_counts() {
        let (status, json) = get("/api/health").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["status"], "ok");
        assert_eq!(json["service"], "fluid-server");
        assert!(
            json["version"]
                .as_str()
                .is_some_and(|version| !version.is_empty())
        );
        assert_eq!(json["contract"], fluid_core::CONTRACT_VERSION);
        assert_eq!(json["dataSource"], "demo");
        assert!(json["projectCount"].as_u64().is_some());
        assert!(json["tasks"].as_u64().is_some());
        assert!(json["changedFiles"].as_array().is_some());
        assert!(json["symbols"].as_u64().unwrap_or_default() > 0);
        assert!(json["cells"].as_u64().unwrap_or_default() > 0);
    }

    #[tokio::test]
    async fn matrix_and_impact_expose_the_demo_graph() {
        let (matrix_status, matrix) = get("/api/matrix").await;
        assert_eq!(matrix_status, StatusCode::OK);
        assert_eq!(matrix["generation"], "demo@2026-11-25");
        assert!(!matrix["cells"].as_array().expect("cells").is_empty());

        let (impact_status, impact) = get("/api/impact").await;
        assert_eq!(impact_status, StatusCode::OK);
        assert!(impact["head"].is_null());
        assert!(!impact["changedCells"].as_array().expect("cells").is_empty());
    }

    #[tokio::test]
    async fn entity_route_uses_the_path_key() {
        let uri = format!("/api/entity/{TAG_PATH}");
        let (status, json) = get(&uri).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["entity"]["key"], TAG_KEY);
        assert_eq!(json["entity"]["name"], "TagStore");
        assert_eq!(json["status"], "accepted");
        assert_eq!(json["tags"]["layer"], "business");
    }

    #[tokio::test]
    async fn unknown_entity_is_not_found() {
        let (status, json) = get("/api/entity/does-not-exist").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(json["error"].as_str().is_some());
    }

    #[tokio::test]
    async fn relations_rejects_an_unknown_direction() {
        let uri = format!("/api/relations/{TAG_PATH}?direction=sideways");
        let (status, json) = get(&uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(json["error"].as_str().is_some());
    }

    #[tokio::test]
    async fn post_tag_validates_and_upserts() {
        let valid = json!({
            "version": 1,
            "id": "",
            "target": { "key": "src/util/hashKey.ts#hashKey", "kind": "method", "name": "hashKey" },
            "tags": { "concern": ["core"] },
            "provenance": { "by": "agent", "at": "2026-11-25T12:00:00Z" },
            "status": "proposed"
        });
        let response = app()
            .oneshot(
                Request::post("/api/tags")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(valid.to_string()))
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("body");
        let stored: Value = serde_json::from_slice(&body).expect("json");
        assert!(stored["id"].as_str().is_some_and(|id| !id.is_empty()));

        let invalid = json!({
            "version": 1,
            "id": "blank-value",
            "target": { "key": "src/util/hashKey.ts#hashKey", "kind": "method", "name": "hashKey" },
            "tags": { "concern": [" "] },
            "provenance": { "by": "human", "at": "2026-11-25T12:00:00Z" }
        });
        let response = app()
            .oneshot(
                Request::post("/api/tags")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(invalid.to_string()))
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
