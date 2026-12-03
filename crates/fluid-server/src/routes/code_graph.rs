//! `GET /api/code-graph`: the active workspace's `CodeGraph` as the Structure graph tab draws it
//! (#238, ADR-0003). The projection (nodes with their matrix cell, index edges, degrees) is built
//! once per generation and cached as serialized JSON on the snapshot, so a request is a byte copy.
//! The client renders it and never recomputes cells or degrees (AGENTS.md rule 3).

use axum::{
    body::Bytes,
    extract::State,
    http::header,
    response::{IntoResponse, Response},
};
use fluid_core::{CellIndex, CodeGraphView, code_graph_view};

use crate::{AppState, error::ApiError};

pub(super) async fn view(State(state): State<AppState>) -> Result<Response, ApiError> {
    let workspace = state.workspace().await;
    let body = tokio::task::spawn_blocking(move || -> Result<Bytes, ApiError> {
        if let Some(cached) = workspace.code_graph.get() {
            return Ok(cached.clone());
        }
        let cells = CellIndex::from_spec(&workspace.spec);
        let view: CodeGraphView = code_graph_view(&workspace.generation, &workspace.graph, &cells);
        let encoded = serde_json::to_vec(&view)
            .map_err(|error| ApiError::internal(format!("code graph encoding failed: {error}")))?;
        Ok(workspace
            .code_graph
            .get_or_init(|| Bytes::from(encoded))
            .clone())
    })
    .await
    .map_err(|error| ApiError::internal(format!("code graph task stopped: {error}")))??;
    Ok(([(header::CONTENT_TYPE, "application/json")], body).into_response())
}

#[cfg(test)]
mod tests {
    use crate::{AppState, routes::test_support::get_on};
    use axum::http::StatusCode;
    use fluid_core::CodeGraphView;

    #[tokio::test]
    async fn serves_the_code_graph_of_the_active_workspace_with_consistent_indices() {
        let app = crate::app(
            AppState::try_new_in(
                std::env::temp_dir().join(format!("fluid-code-graph-route-{}", std::process::id())),
            )
            .expect("state"),
        );
        let (status, body) = get_on(&app, "/api/code-graph").await;
        assert_eq!(status, StatusCode::OK);
        let view: CodeGraphView = serde_json::from_value(body).expect("code graph view");
        assert!(!view.nodes.is_empty(), "the demo workspace has entities");
        assert!(view.nodes.iter().any(|node| node.cell.is_some()));
        let node_count = view.nodes.len() as u32;
        assert!(
            view.edges
                .iter()
                .all(|edge| edge.from < node_count && edge.to < node_count)
        );
        let out_total: u32 = view.nodes.iter().map(|node| node.out_degree).sum();
        let in_total: u32 = view.nodes.iter().map(|node| node.in_degree).sum();
        assert_eq!(out_total as usize, view.edges.len());
        assert_eq!(in_total as usize, view.edges.len());
    }

    #[tokio::test]
    async fn repeated_requests_return_the_same_cached_projection() {
        let app = crate::app(
            AppState::try_new_in(
                std::env::temp_dir().join(format!("fluid-code-graph-cache-{}", std::process::id())),
            )
            .expect("state"),
        );
        let (_, first) = get_on(&app, "/api/code-graph").await;
        let (_, second) = get_on(&app, "/api/code-graph").await;
        assert_eq!(first, second);
    }
}
