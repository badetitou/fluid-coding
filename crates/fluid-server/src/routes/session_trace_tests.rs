//! The plain trace route reads the same resolution as the graph route.

use std::fs;

use axum::{Router, http::StatusCode};
use fluid_core::session_graph::SessionTrace;

use super::session_analysis_tests::{get_json, seed_chat, state};

#[tokio::test]
async fn trace_route_returns_the_sessions_and_spans_the_graph_is_built_from() {
    let (state, root) = state("trace-route");
    seed_chat(&root, "conv-1", "task-1", "agent-1");
    let app = Router::new().nest("/api", crate::routes::api(state));
    let (status, body) = get_json(&app, "/api/session-analysis/trace?ids=conv-1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let trace: SessionTrace = serde_json::from_value(body).expect("trace");
    assert_eq!(trace.sessions[0].id, "conv-1");
    let (status, _) = get_json(&app, "/api/session-analysis/trace?ids=").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let _ = fs::remove_dir_all(root);
}
