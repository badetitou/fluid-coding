//! Unit tests for the pure trace → graph transform.

use super::*;

fn session(id: &str) -> TraceSession {
    TraceSession {
        id: id.into(),
        title: format!("Session {id}"),
        agent: "fluid".into(),
        provider: "claude-code".into(),
        conversation_id: Some(format!("conv-{id}")),
        start_ms: 0,
        end_ms: 100,
    }
}

fn span(id: &str, parent: Option<&str>, operation: &str, start_ms: i64) -> TraceSpan {
    TraceSpan {
        span_id: id.into(),
        parent_span_id: parent.map(str::to_string),
        trace_id: "trace-1".into(),
        conversation_id: Some("conv-s".into()),
        session_id: Some("s".into()),
        operation: operation.into(),
        name: id.into(),
        agent_name: Some("fluid".into()),
        provider_name: Some("claude-code".into()),
        start_ms,
        end_ms: start_ms + 10,
        duration_ms: 10,
        tokens: None,
        error_type: None,
        tool_name: if operation == "execute_tool" {
            Some(id.into())
        } else {
            None
        },
        tool_call_id: None,
        content_ref: None,
        attributes: Vec::new(),
    }
}

fn tool_trace() -> SessionTrace {
    let mut tool_2 = span("t2", Some("root"), "execute_tool", 20);
    tool_2.error_type = Some("tool_error".into());
    SessionTrace {
        sessions: vec![session("s")],
        spans: vec![
            span("root", None, "invoke_agent", 0),
            span("turn-a", Some("root"), "chat", 10),
            span("t1", Some("turn-a"), "execute_tool", 20),
            tool_2,
            span("t3", Some("turn-a"), "execute_tool", 20),
            span("turn-b", Some("root"), "chat", 40),
        ],
    }
}

fn fixture() -> SessionTrace {
    let json = include_str!("../../../../fixtures/contracts/session-graph.json");
    serde_json::from_str(json).expect("session-graph fixture")
}

fn node_for_span<'a>(graph: &'a SessionGraph, span_id: &str) -> Option<&'a GraphNode> {
    graph
        .nodes
        .iter()
        .find(|node| node.span_id.as_deref() == Some(span_id))
}

#[test]
fn default_options_match_the_frozen_contract() {
    let options = GraphOptions::default();
    assert_eq!(options.max_nodes, 300);
    assert_eq!(options.max_calls_per_batch, 8);
    assert!(options.expanded.is_empty());
}

#[test]
fn three_consecutive_tool_calls_collapse_into_one_edge() {
    let trace = tool_trace();
    let graph = build_session_graph(&trace, &GraphOptions::default());

    assert_eq!(graph.edges.len(), 1);
    let edge = &graph.edges[0];
    assert_eq!(edge.call_count, 3);
    assert_eq!(edge.total_duration_ms, 30);
    assert_eq!(edge.avg_duration_ms, 10);
    assert_eq!(edge.error_count, 1);
    assert_eq!(edge.tool_names, vec!["t1", "t2", "t3"]);
    assert!((0.0..=1.0).contains(&edge.intensity));
    assert_eq!(graph.stats.tool_call_count, 3);
    assert_eq!(graph.stats.edge_count, 1);
    assert_eq!(graph.stats.dropped_nodes, 0);
}

#[test]
fn an_expanded_batch_emits_bounded_tool_nodes() {
    let trace = tool_trace();
    let options = GraphOptions {
        max_calls_per_batch: 2,
        expanded: vec!["t1".into()],
        ..GraphOptions::default()
    };
    let graph = build_session_graph(&trace, &options);

    let tools: Vec<&GraphNode> = graph
        .nodes
        .iter()
        .filter(|node| node.kind == "tool")
        .collect();
    assert_eq!(tools.len(), 2);
    let batch = node_for_span(&graph, "t1").expect("batch node");
    assert_eq!(batch.kind, "toolBatch");
    assert!(batch.expanded);
    assert!(batch.expandable);
    assert_eq!(batch.children.len(), 2);
    assert_eq!(graph.stats.dropped_nodes, 1);
    assert_eq!(graph.edges.len(), 1);
}

#[test]
fn a_nested_invoke_agent_becomes_a_subagent_group() {
    let trace = fixture();
    let graph = build_session_graph(&trace, &GraphOptions::default());

    let subagent = node_for_span(&graph, "span-subagent").expect("subagent node");
    assert_eq!(subagent.kind, "subagent");
    assert_eq!(subagent.session_id, "agent-7");
    assert!(!subagent.children.is_empty());
    let batch = node_for_span(&graph, "span-tool-1").expect("batch node");
    assert_eq!(batch.kind, "toolBatch");
    assert_eq!(batch.parent_id.as_deref(), Some(subagent.id.as_str()));
    assert!(subagent.children.contains(&batch.id));
}

#[test]
fn equal_timestamps_order_by_span_id_regardless_of_input_order() {
    let forward = SessionTrace {
        sessions: vec![session("s")],
        spans: vec![span("b", None, "chat", 5), span("a", None, "chat", 5)],
    };
    let mut reversed = forward.clone();
    reversed.spans.reverse();

    let left = build_session_graph(&forward, &GraphOptions::default());
    let right = build_session_graph(&reversed, &GraphOptions::default());
    assert_eq!(
        serde_json::to_value(&left).expect("left graph"),
        serde_json::to_value(&right).expect("right graph")
    );
}

#[test]
fn missing_parents_and_cycles_never_panic_or_dangle() {
    let mut cyclic_a = span("a", Some("b"), "chat", 1);
    cyclic_a.session_id = Some("s".into());
    let mut cyclic_b = span("b", Some("a"), "message", 2);
    cyclic_b.session_id = Some("s".into());
    let mut missing = span("missing-parent", Some("nope"), "chat", 3);
    missing.session_id = Some("s".into());
    let trace = SessionTrace {
        sessions: vec![session("s")],
        spans: vec![cyclic_a, cyclic_b, missing],
    };

    let graph = build_session_graph(&trace, &GraphOptions::default());
    assert_eq!(graph.nodes.len(), 4);
    assert_eq!(graph.stats.dropped_nodes, 0);
    let ids: Vec<&str> = graph.nodes.iter().map(|node| node.id.as_str()).collect();
    for node in &graph.nodes {
        if let Some(parent) = &node.parent_id {
            assert!(ids.contains(&parent.as_str()), "dangling parent {parent}");
        }
    }
    let orphan = node_for_span(&graph, "missing-parent").expect("orphan node");
    assert_eq!(orphan.parent_id.as_deref(), Some("session:s"));
}

#[test]
fn max_nodes_counts_every_dropped_node() {
    let options = GraphOptions {
        max_nodes: 2,
        ..GraphOptions::default()
    };
    let graph = build_session_graph(&tool_trace(), &options);
    assert_eq!(graph.nodes.len(), 2);
    assert_eq!(graph.stats.dropped_nodes, 3);
    // One session, one root span, two turns and one collapsed batch were planned.
    assert_eq!(graph.stats.dropped_nodes as usize + graph.nodes.len(), 5);
}

#[test]
fn fixture_round_trips_and_builds_a_graph() {
    let trace = fixture();
    let value = serde_json::to_value(&trace).expect("serialize fixture");
    let reparsed: SessionTrace = serde_json::from_value(value.clone()).expect("reparse fixture");
    assert_eq!(serde_json::to_value(&reparsed).expect("reserialize"), value);

    let graph = build_session_graph(&trace, &GraphOptions::default());
    assert_eq!(graph.sessions.len(), 2);
    assert_eq!(trace.spans.len(), 7);
    assert_eq!(graph.stats.tool_call_count, 3);
    assert_eq!(graph.edges.len(), 1);
    assert_eq!(graph.edges[0].call_count, 3);
    assert!(
        graph.nodes.iter().any(
            |node| node.kind == "exception" && node.error_type.as_deref() == Some("tool_error")
        )
    );
}

#[test]
fn missing_span_ids_still_get_stable_identifiers() {
    let mut anonymous = span("", None, "chat", 0);
    anonymous.session_id = None;
    anonymous.conversation_id = None;
    let trace = SessionTrace {
        sessions: Vec::new(),
        spans: vec![anonymous],
    };
    let left = build_session_graph(&trace, &GraphOptions::default());
    let right = build_session_graph(&trace, &GraphOptions::default());
    assert_eq!(left.nodes.len(), 1);
    assert_eq!(left.nodes[0].id, "span:span-0");
    assert_eq!(
        serde_json::to_value(left).expect("left"),
        serde_json::to_value(right).expect("right")
    );
}

fn rects_overlap(a: &GraphNode, b: &GraphNode) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn is_ancestor(graph: &SessionGraph, ancestor: &str, node: &GraphNode) -> bool {
    let mut cursor = node.parent_id.as_deref();
    for _ in 0..graph.nodes.len() {
        let Some(id) = cursor else {
            return false;
        };
        if id == ancestor {
            return true;
        }
        cursor = graph
            .nodes
            .iter()
            .find(|candidate| candidate.id == id)
            .and_then(|candidate| candidate.parent_id.as_deref());
    }
    false
}

/// Every pair of nodes that are not in an ancestor relation must have disjoint rectangles.
fn assert_no_overlap(graph: &SessionGraph) {
    for (index, a) in graph.nodes.iter().enumerate() {
        for b in &graph.nodes[index + 1..] {
            if is_ancestor(graph, &a.id, b) || is_ancestor(graph, &b.id, a) {
                continue;
            }
            assert!(
                !rects_overlap(a, b),
                "{} ({}, {}) overlaps {} ({}, {})",
                a.id,
                a.x,
                a.y,
                b.id,
                b.x,
                b.y
            );
        }
    }
}

fn node_by_span<'a>(graph: &'a SessionGraph, span_id: &str) -> &'a GraphNode {
    node_for_span(graph, span_id).expect("node for span")
}

#[test]
fn sibling_turns_and_their_batches_do_not_overlap() {
    let trace = SessionTrace {
        sessions: vec![session("s")],
        spans: vec![
            span("root", None, "invoke_agent", 0),
            span("turn-1", Some("root"), "chat", 10),
            span("tool-1", Some("turn-1"), "execute_tool", 20),
            span("turn-2", Some("root"), "chat", 30),
            span("tool-2", Some("turn-2"), "execute_tool", 40),
            span("turn-3", Some("root"), "chat", 50),
            span("tool-3", Some("turn-3"), "execute_tool", 60),
        ],
    };
    let graph = build_session_graph(&trace, &GraphOptions::default());

    assert_no_overlap(&graph);
    let turns: Vec<f64> = ["turn-1", "turn-2", "turn-3"]
        .iter()
        .map(|id| node_by_span(&graph, id).x)
        .collect();
    assert!(turns[0] < turns[1] && turns[1] < turns[2], "{turns:?}");
}

#[test]
fn a_chained_shape_does_not_overlap_its_batches_or_the_root() {
    let trace = SessionTrace {
        sessions: vec![session("s")],
        spans: vec![
            span("root", None, "invoke_agent", 0),
            span("turn-1", Some("root"), "chat", 10),
            span("tool-1", Some("turn-1"), "execute_tool", 20),
            span("turn-2", Some("turn-1"), "chat", 30),
            span("tool-2", Some("turn-2"), "execute_tool", 40),
            span("tool-3", Some("turn-2"), "execute_tool", 45),
        ],
    };
    let options = GraphOptions {
        expanded: vec!["tool-2".into()],
        ..GraphOptions::default()
    };
    let graph = build_session_graph(&trace, &options);

    assert_no_overlap(&graph);
    let lane = graph
        .nodes
        .iter()
        .find(|node| node.kind == "session")
        .expect("session node");
    let root = node_by_span(&graph, "root");
    assert!(
        root.y >= lane.y + lane.height,
        "root overlaps the session node"
    );
}

#[test]
fn existing_nodes_keep_their_position_when_the_trace_grows() {
    let spans = vec![
        span("root", None, "invoke_agent", 0),
        span("turn-1", Some("root"), "chat", 10),
        span("tool-1", Some("turn-1"), "execute_tool", 20),
        span("turn-2", Some("root"), "chat", 30),
        span("tool-2", Some("turn-2"), "execute_tool", 40),
    ];
    let options = GraphOptions {
        expanded: vec!["tool-1".into()],
        ..GraphOptions::default()
    };
    let before = build_session_graph(
        &SessionTrace {
            sessions: vec![session("s")],
            spans: spans[..3].to_vec(),
        },
        &options,
    );
    let after = build_session_graph(
        &SessionTrace {
            sessions: vec![session("s")],
            spans,
        },
        &options,
    );

    for node in &before.nodes {
        let grown = after
            .nodes
            .iter()
            .find(|candidate| candidate.id == node.id)
            .expect("node survives growth");
        assert_eq!((grown.x, grown.y), (node.x, node.y), "{}", node.id);
    }
}
