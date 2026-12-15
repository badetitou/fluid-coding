//! A chat whose agent exported no telemetry is analysed from its stored transcript.

use std::fs;

use axum::{Router, http::StatusCode};
use fluid_core::{
    AgentTranscript, ChatSession, ToolActivity, ToolStatus,
    session_graph::{SessionGraph, SpanAttribute, TraceSpan},
};

use super::session_analysis_tests::{get_json, seed_chat, state};

fn tool(id: &str, name: &str) -> ToolActivity {
    ToolActivity {
        id: id.into(),
        name: name.into(),
        summary: String::new(),
        status: ToolStatus::Done,
        output: None,
        run: None,
        position: 0,
        question: None,
        at: None,
        ended_at: None,
    }
}

/// Rewrites the seeded chat so its turn records two calls and a sub-agent with one call.
fn add_tools(root: &std::path::Path, id: &str) {
    let path = root.join(format!(".fluid-coding/sessions/{id}.json"));
    let mut chat: ChatSession =
        serde_json::from_str(&fs::read_to_string(&path).expect("read chat")).expect("chat");
    let mut task = tool("task_1", "Task");
    task.summary = "Explore the parser".into();
    task.run = Some(AgentTranscript {
        messages: Vec::new(),
        tools: vec![tool("in_1", "Grep")],
        open: false,
    });
    chat.turns[0].tools = vec![tool("a", "Read"), task, tool("b", "Edit")];
    fs::write(&path, serde_json::to_string(&chat).expect("serialize")).expect("write chat");
}

#[tokio::test]
async fn a_chat_without_telemetry_shows_its_recorded_calls_and_subagents() {
    let (state, root) = state("transcript");
    seed_chat(&root, "chat-1", "local:1", "claude-chat-1");
    add_tools(&root, "chat-1");
    let router = Router::new().nest("/api", crate::routes::api(state));

    let (status, body) = get_json(&router, "/api/session-analysis?ids=chat-1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let graph: SessionGraph = serde_json::from_value(body).expect("graph");
    assert_eq!(graph.stats.tool_call_count, 3);
    let kinds: Vec<&str> = graph.nodes.iter().map(|node| node.kind.as_str()).collect();
    assert!(kinds.contains(&"turn"), "{kinds:?}");
    let subagent = graph
        .nodes
        .iter()
        .find(|node| node.kind == "subagent")
        .expect("subagent node");
    assert_eq!(subagent.label, "Task · Explore the parser");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn recorded_telemetry_wins_over_the_transcript() {
    let (state, root) = state("transcript-telemetry");
    seed_chat(&root, "chat-1", "local:1", "agent-9");
    add_tools(&root, "chat-1");
    let recorded = TraceSpan {
        span_id: "span-1".into(),
        parent_span_id: None,
        trace_id: "trace-1".into(),
        conversation_id: Some("chat-1".into()),
        session_id: Some("agent-9".into()),
        operation: "execute_tool".into(),
        name: "read".into(),
        agent_name: None,
        provider_name: None,
        start_ms: 10,
        end_ms: 20,
        duration_ms: 10,
        tokens: None,
        error_type: None,
        tool_name: Some("read".into()),
        tool_call_id: None,
        content_ref: None,
        attributes: vec![SpanAttribute {
            key: "k".into(),
            value: "v".into(),
        }],
        ..Default::default()
    };
    state
        .inner
        .traces
        .lock()
        .await
        .append("chat-1", &[recorded])
        .expect("append");
    let router = Router::new().nest("/api", crate::routes::api(state));

    let (status, body) = get_json(&router, "/api/session-analysis?ids=chat-1").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let graph: SessionGraph = serde_json::from_value(body).expect("graph");
    assert_eq!(graph.stats.tool_call_count, 1);
    assert!(graph.nodes.iter().all(|node| node.kind != "subagent"));
    let _ = fs::remove_dir_all(root);
}
