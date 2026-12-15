//! MCP servers as nodes. A tool call whose span carries an `mcp.server` attribute is not part of
//! the anonymous tool batch between two turns: the calls go to one node per server and lane, and
//! each batch of calls to it is one aggregated edge from the turn that made them.

use std::collections::BTreeMap;

use super::batch::{BatchPlan, summarize_batch};
use super::layout::Builder;
use super::model::{GraphNode, TraceSpan};
use super::resolve::{lane_u32, session_for_span};

/// Span attribute set by the server's provider adapter.
const MCP_SERVER: &str = "mcp.server";
const MCP_WIDTH: f64 = 200.0;
const MCP_HEIGHT: f64 = 72.0;

/// The server a span's `mcp.server` attribute names, when it is set and not empty.
pub(super) fn mcp_server_of(span: &TraceSpan) -> Option<&str> {
    span.attributes
        .iter()
        .find(|attribute| attribute.key == MCP_SERVER && !attribute.value.is_empty())
        .map(|attribute| attribute.value.as_str())
}

impl<'a> Builder<'a> {
    /// Splits pending tool spans into MCP calls (by server, in call order) and the others.
    pub(super) fn split_mcp(&self, indices: Vec<usize>) -> (Vec<(String, Vec<usize>)>, Vec<usize>) {
        let mut servers: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut rest = Vec::new();
        for index in indices {
            match self.mcp_server(index) {
                Some(server) => servers.entry(server).or_default().push(index),
                None => rest.push(index),
            }
        }
        (servers.into_iter().collect(), rest)
    }

    fn mcp_server(&self, index: usize) -> Option<String> {
        self.trace
            .spans
            .get(index)
            .and_then(mcp_server_of)
            .map(str::to_string)
    }

    pub(super) fn flush_mcp(
        &mut self,
        lane: usize,
        source: Option<&str>,
        calls: Vec<(String, Vec<usize>)>,
    ) {
        for (server, indices) in calls {
            let Some(source_id) = source else {
                self.dropped = self.dropped.saturating_add(1);
                continue;
            };
            let first = indices[0];
            let summary = summarize_batch(&self.trace.spans, &indices);
            let node_id = format!("mcp:{lane}:{server}");
            let position = match self.node_index.get(&node_id) {
                Some(&position) => position,
                None => {
                    let span = &self.trace.spans[first];
                    let depth = self.depths[first];
                    let size = self.oriented((MCP_WIDTH, MCP_HEIGHT));
                    let (x, y) = self.place_node(Some(source_id), lane, depth, size);
                    let node = GraphNode {
                        id: self.reserve(node_id.clone()),
                        kind: "mcpServer".into(),
                        label: server.clone(),
                        session_id: session_for_span(span, lane, self.trace),
                        span_id: None,
                        parent_id: Some(source_id.to_string()),
                        depth,
                        lane: lane_u32(lane),
                        x,
                        y,
                        width: size.0,
                        height: size.1,
                        duration_ms: 0,
                        start_ms: span.start_ms,
                        tokens: None,
                        expandable: false,
                        expanded: false,
                        children: Vec::new(),
                        content_ref: None,
                        error_type: None,
                    };
                    if !self.push_placed(node) {
                        self.dropped = self.dropped.saturating_add(1);
                        continue;
                    }
                    self.node_index[&node_id]
                }
            };
            let node = &mut self.nodes[position];
            node.duration_ms = node.duration_ms.saturating_add(summary.total_duration_ms);
            if node.error_type.is_none() {
                node.error_type = summary.error_type.clone();
            }
            for &index in &indices {
                self.span_node_ids[index] = Some(node_id.clone());
            }
            let edge_id = format!("mcp:{}", self.trace.spans[first].span_id);
            self.batches.push(BatchPlan {
                id: edge_id,
                source: source_id.to_string(),
                target: node_id,
                span_indices: indices,
                summary,
            });
        }
    }
}
