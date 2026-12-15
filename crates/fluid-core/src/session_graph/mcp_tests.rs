//! MCP calls become one node per server, with an aggregated edge from the turn that made them.

use super::*;

fn span(id: &str, parent: Option<&str>, operation: &str, start_ms: i64) -> TraceSpan {
    TraceSpan {
        span_id: id.into(),
        parent_span_id: parent.map(str::to_string),
        trace_id: "trace-1".into(),
        conversation_id: Some("conv-s".into()),
        session_id: Some("s".into()),
        operation: operation.into(),
        name: id.into(),
        agent_name: None,
        provider_name: None,
        start_ms,
        end_ms: start_ms + 10,
        duration_ms: 10,
        tokens: None,
        error_type: None,
        tool_name: (operation == "execute_tool").then(|| id.to_string()),
        tool_call_id: None,
        content_ref: None,
        attributes: Vec::new(),
        ..Default::default()
    }
}

fn mcp(mut span: TraceSpan, server: &str) -> TraceSpan {
    span.attributes.push(SpanAttribute {
        key: "mcp.server".into(),
        value: server.into(),
    });
    span
}

fn trace(spans: Vec<TraceSpan>) -> SessionTrace {
    SessionTrace {
        sessions: vec![TraceSession {
            id: "s".into(),
            title: "Session".into(),
            agent: "opencode".into(),
            provider: "opencode".into(),
            conversation_id: Some("conv-s".into()),
            start_ms: 0,
            end_ms: 100,
        }],
        spans,
    }
}

#[test]
fn calls_to_one_server_share_a_node_across_turns() {
    let graph = build_session_graph(
        &trace(vec![
            span("turn-a", None, "chat", 0),
            mcp(span("m1", Some("turn-a"), "execute_tool", 20), "pharo"),
            mcp(span("m2", Some("turn-a"), "execute_tool", 21), "pharo"),
            span("turn-b", None, "chat", 40),
            mcp(span("m3", Some("turn-b"), "execute_tool", 50), "pharo"),
        ]),
        &GraphOptions::default(),
    );
    let servers: Vec<_> = graph
        .nodes
        .iter()
        .filter(|n| n.kind == "mcpServer")
        .collect();
    assert_eq!(servers.len(), 1, "one node for the server");
    assert_eq!(servers[0].label, "pharo");
    assert_eq!(servers[0].duration_ms, 30);
    let into_server: Vec<_> = graph
        .edges
        .iter()
        .filter(|edge| edge.target == servers[0].id)
        .collect();
    assert_eq!(into_server.len(), 2, "one edge per turn that called it");
    assert_eq!(into_server[0].call_count, 2);
    assert_eq!(into_server[1].call_count, 1);
    assert!(graph.nodes.iter().all(|node| node.kind != "toolBatch"));
}

#[test]
fn builtin_and_mcp_calls_in_one_turn_are_split() {
    let graph = build_session_graph(
        &trace(vec![
            span("turn-a", None, "chat", 0),
            span("read", Some("turn-a"), "execute_tool", 20),
            mcp(span("m1", Some("turn-a"), "execute_tool", 21), "github"),
            mcp(span("m2", Some("turn-a"), "execute_tool", 22), "pharo"),
        ]),
        &GraphOptions::default(),
    );
    let mut labels: Vec<_> = graph
        .nodes
        .iter()
        .filter(|n| n.kind == "mcpServer")
        .map(|n| n.label.clone())
        .collect();
    labels.sort();
    assert_eq!(labels, ["github", "pharo"]);
    assert_eq!(
        graph.nodes.iter().filter(|n| n.kind == "toolBatch").count(),
        1,
        "the built-in call keeps its batch"
    );
    assert_eq!(
        graph
            .edges
            .iter()
            .filter(|edge| edge.call_count > 0)
            .count(),
        3
    );
}
