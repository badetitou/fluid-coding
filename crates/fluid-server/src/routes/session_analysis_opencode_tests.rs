//! opencode exports its own spans under its own ids; analysis must still find them from the chat.

use std::fs;

use axum::{Router, http::StatusCode};
use fluid_core::session_graph::{SessionGraph, SpanAttribute, TraceSpan};

use super::session_analysis_tests::{get_json, seed_chat, state};

fn oc_span(id: &str, operation: &str, session: &str, trace: &str, start_ms: i64) -> TraceSpan {
    TraceSpan {
        span_id: id.into(),
        parent_span_id: None,
        trace_id: trace.into(),
        // opencode has no conversation id: the receiver falls back to the trace id.
        conversation_id: Some(trace.into()),
        session_id: Some(session.into()),
        operation: operation.into(),
        name: operation.into(),
        agent_name: None,
        provider_name: None,
        start_ms,
        end_ms: start_ms + 5,
        duration_ms: 5,
        tokens: None,
        error_type: None,
        tool_name: None,
        tool_call_id: None,
        content_ref: None,
        attributes: vec![SpanAttribute {
            key: "resource.service.name".into(),
            value: "opencode".into(),
        }],
        ..Default::default()
    }
}

#[tokio::test]
async fn a_chat_finds_opencode_spans_by_the_session_id_its_turn_recorded() {
    let (state, root) = state("opencode");
    seed_chat(&root, "chat-1", "local:1", "ses_abc");
    {
        let store = state.inner.traces.lock().await;
        let mut mcp_call = oc_span("tool-2", "Tool.execute", "ses_abc", "trace-oc", 30);
        mcp_call.tool_name = Some("pharo_image_list".into());
        let mut read = oc_span("tool-1", "Tool.execute", "ses_abc", "trace-oc", 20);
        read.tool_name = Some("read".into());
        // A sub-agent's own session shares the trace but not the session id.
        let child = oc_span(
            "child-turn",
            "SessionStep.attempt",
            "ses_child",
            "trace-oc",
            40,
        );
        store
            .append(
                "trace-oc",
                &[
                    oc_span("turn-1", "SessionStep.attempt", "ses_abc", "trace-oc", 10),
                    read,
                    mcp_call,
                    oc_span("noise", "FileSystem.isFile", "ses_abc", "trace-oc", 11),
                    child,
                ],
            )
            .expect("spans");
        // Another run's trace must stay out.
        store
            .append(
                "trace-other",
                &[oc_span(
                    "other",
                    "SessionStep.attempt",
                    "ses_other",
                    "trace-other",
                    12,
                )],
            )
            .expect("other");
    }
    let router = Router::new().nest("/api", crate::routes::api(state));
    let (status, body) = get_json(&router, "/api/session-analysis?ids=chat-1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let graph: SessionGraph = serde_json::from_value(body).expect("graph");
    let labels = |kind: &str| -> Vec<String> {
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == kind)
            .map(|node| node.label.clone())
            .collect()
    };
    assert_eq!(
        labels("turn").len(),
        2,
        "the run's step and its sub-agent's"
    );
    assert_eq!(labels("mcpServer"), ["pharo"]);
    assert_eq!(graph.stats.tool_call_count, 2);
    assert!(
        graph
            .nodes
            .iter()
            .all(|node| node.label != "FileSystem.isFile")
    );
    assert!(
        graph.sessions[0].end_ms > 0,
        "the session shows its duration"
    );
    let _ = fs::remove_dir_all(root);
}
