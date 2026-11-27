//! Graph edges: aggregated call edges into tool batches and MCP servers, and a plain link from every
//! other node to its parent.

use std::collections::BTreeSet;

use super::layout::Builder;
use super::model::GraphEdge;

/// Calls at which an edge is drawn at full intensity, whatever the row limit of an open batch.
const INTENSITY_CALLS: f64 = 8.0;

impl<'a> Builder<'a> {
    /// Every visible node is linked to the node it came from. Calls arrive on aggregated edges
    /// (into a tool batch or an MCP server); every other node gets a plain link (no calls) from its
    /// parent. Nodes drawn inside their parent's box — a sub-agent's direct children, the tool rows
    /// of an open batch — need no line: the box already shows where they belong.
    pub(super) fn edges(&self) -> Vec<GraphEdge> {
        let mut edges: Vec<GraphEdge> = self
            .batches
            .iter()
            .filter(|batch| !self.is_group(&batch.source))
            .map(|batch| {
                let call_count = u32::try_from(batch.span_indices.len()).unwrap_or(u32::MAX);
                let divisor = INTENSITY_CALLS;
                GraphEdge {
                    id: format!("edge:{}", batch.id),
                    source: batch.source.clone(),
                    target: batch.target.clone(),
                    call_count,
                    total_duration_ms: batch.summary.total_duration_ms,
                    avg_duration_ms: if call_count == 0 {
                        0
                    } else {
                        batch.summary.total_duration_ms / u64::from(call_count)
                    },
                    error_count: batch.summary.error_count,
                    intensity: (f64::from(call_count) / divisor).clamp(0.0, 1.0),
                    label: batch.summary.label.clone(),
                    tool_names: batch.summary.tool_names.clone(),
                }
            })
            .collect();
        let fed: BTreeSet<&str> = self
            .batches
            .iter()
            .map(|batch| batch.target.as_str())
            .collect();
        for node in &self.nodes {
            let Some(parent) = node.parent_id.as_deref() else {
                continue;
            };
            if node.kind == "tool" || fed.contains(node.id.as_str()) || self.is_group(parent) {
                continue;
            }
            if !self.node_index.contains_key(parent) {
                continue;
            }
            edges.push(GraphEdge {
                id: format!("link:{}", node.id),
                source: parent.to_string(),
                target: node.id.clone(),
                call_count: 0,
                total_duration_ms: 0,
                avg_duration_ms: 0,
                error_count: 0,
                intensity: 0.0,
                label: String::new(),
                tool_names: Vec::new(),
            });
        }
        edges
    }

    fn is_group(&self, id: &str) -> bool {
        self.node_index
            .get(id)
            .is_some_and(|&position| self.nodes[position].kind == "subagent")
    }
}
