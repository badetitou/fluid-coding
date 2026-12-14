//! Groups the sessions of one parent ticket under a single `task` node, so a run that spans
//! several child tickets reads as one graph. Pure: it only adds a node and its links.

use super::model::{GraphEdge, GraphNode, LayoutDirection, SessionGraph};

const GROUP_WIDTH: f64 = 260.0;
const GROUP_HEIGHT: f64 = 80.0;
const GROUP_GAP: f64 = 60.0;

/// Id of the group node for a parent task key.
pub fn parent_group_id(parent_key: &str) -> String {
    format!("task:{parent_key}")
}

/// Adds a `task` node (labelled with the parent title) above the graph, linked to every session
/// root node. The sessions' own nodes are untouched. A parent with no session leaves the graph
/// unchanged, so the page keeps its empty state.
pub fn group_under_parent(graph: &mut SessionGraph, parent_key: &str, title: &str) {
    let id = parent_group_id(parent_key);
    let roots: Vec<String> = graph
        .nodes
        .iter()
        .filter(|node| node.kind == "session" && node.parent_id.is_none())
        .map(|node| node.id.clone())
        .collect();
    if roots.is_empty() {
        return;
    }
    let left = graph.nodes.iter().map(|n| n.x).fold(f64::MAX, f64::min);
    let top = graph.nodes.iter().map(|n| n.y).fold(f64::MAX, f64::min);
    let (left, top) = if graph.nodes.is_empty() {
        (0.0, 0.0)
    } else {
        (left, top)
    };
    let (x, y) = match graph.direction {
        LayoutDirection::Down => (left, top - GROUP_HEIGHT - GROUP_GAP),
        LayoutDirection::Right => (left - GROUP_WIDTH - GROUP_GAP, top),
    };
    let start_ms = graph.sessions.iter().map(|s| s.start_ms).min().unwrap_or(0);
    graph.nodes.insert(
        0,
        GraphNode {
            id: id.clone(),
            kind: "task".into(),
            label: title.to_string(),
            session_id: String::new(),
            span_id: None,
            parent_id: None,
            depth: 0,
            lane: 0,
            x,
            y,
            width: GROUP_WIDTH,
            height: GROUP_HEIGHT,
            duration_ms: graph.stats.total_duration_ms,
            start_ms,
            tokens: None,
            expandable: false,
            expanded: false,
            children: roots.clone(),
            content_ref: None,
            error_type: None,
        },
    );
    for root in roots {
        graph.edges.push(GraphEdge {
            id: format!("{id}->{root}"),
            source: id.clone(),
            target: root,
            call_count: 0,
            total_duration_ms: 0,
            avg_duration_ms: 0,
            error_count: 0,
            intensity: 0.0,
            label: String::new(),
            tool_names: Vec::new(),
        });
    }
    graph.stats.node_count = graph.nodes.len();
    graph.stats.edge_count = graph.edges.len();
}

#[cfg(test)]
mod tests {
    use super::super::{GraphOptions, SessionTrace, TraceSession, build_session_graph};
    use super::*;

    fn session(id: &str) -> TraceSession {
        TraceSession {
            id: id.into(),
            title: id.into(),
            agent: String::new(),
            provider: String::new(),
            conversation_id: None,
            start_ms: 0,
            end_ms: 0,
        }
    }

    #[test]
    fn links_the_parent_node_to_every_session_root() {
        let trace = SessionTrace {
            sessions: vec![session("a"), session("b")],
            spans: Vec::new(),
        };
        let mut graph = build_session_graph(&trace, &GraphOptions::default());
        let before = graph.nodes.len();
        group_under_parent(&mut graph, "local:1", "Parent");
        assert_eq!(graph.nodes.len(), before + 1);
        let group = &graph.nodes[0];
        assert_eq!(
            (group.kind.as_str(), group.label.as_str()),
            ("task", "Parent")
        );
        let targets: Vec<&str> = graph.edges.iter().map(|e| e.target.as_str()).collect();
        assert_eq!(targets, ["session:a", "session:b"]);
        assert!(graph.edges.iter().all(|e| e.source == "task:local:1"));
        assert_eq!(graph.stats.node_count, graph.nodes.len());
    }

    #[test]
    fn leaves_the_graph_unchanged_without_session_roots() {
        let trace = SessionTrace {
            sessions: Vec::new(),
            spans: Vec::new(),
        };
        let mut graph = build_session_graph(&trace, &GraphOptions::default());
        group_under_parent(&mut graph, "local:1", "Parent");
        assert!(graph.nodes.is_empty());
        assert!(graph.edges.is_empty());
        assert_eq!(graph.stats.node_count, 0);
    }
}
