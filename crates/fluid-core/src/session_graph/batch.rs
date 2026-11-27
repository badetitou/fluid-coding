//! Tool-batch aggregation and final graph edges.

use std::collections::BTreeSet;

use super::layout::Builder;
use super::model::{GraphEdge, GraphNode, TokenUsage, TraceSpan};
use super::resolve::{add_tokens, lane_u32, reserve, session_for_span, span_identity};

const BATCH_WIDTH: f64 = 220.0;
const COLLAPSED_HEIGHT: f64 = 80.0;
const BATCH_HEADER: f64 = 72.0;
const TOOL_ROW: f64 = 56.0;

const MAX_TOOL_NAMES: usize = 8;

pub(super) struct BatchSummary {
    pub(super) total_duration_ms: u64,
    pub(super) error_count: u32,
    pub(super) tokens: Option<TokenUsage>,
    pub(super) tool_names: Vec<String>,
    pub(super) label: String,
    pub(super) content_ref: Option<String>,
    pub(super) error_type: Option<String>,
}

pub(super) struct BatchPlan {
    pub(super) id: String,
    pub(super) source: String,
    pub(super) target: String,
    pub(super) span_indices: Vec<usize>,
    pub(super) summary: BatchSummary,
}

impl<'a> Builder<'a> {
    pub(super) fn flush_batch(
        &mut self,
        lane: usize,
        source: Option<String>,
        target: Option<String>,
    ) {
        let all = std::mem::take(&mut self.pending);
        // Calls to an MCP server leave the batch: the server is a node of its own.
        let (mcp, indices) = self.split_mcp(all);
        self.flush_mcp(lane, source.as_deref(), mcp);
        if indices.is_empty() {
            return;
        }
        let expanded = indices
            .iter()
            .any(|&i| self.expanded.contains(&self.trace.spans[i].span_id));
        let extra_drops = tool_drop_count(expanded, indices.len());
        let Some(source_id) = source.or_else(|| target.clone()) else {
            self.dropped = self
                .dropped
                .saturating_add(1u32.saturating_add(extra_drops));
            return;
        };
        let target_id = target.unwrap_or_else(|| source_id.clone());
        let first = indices[0];
        let Some(span) = self.trace.spans.get(first) else {
            return;
        };
        let summary = summarize_batch(&self.trace.spans, &indices);
        let batch_id = self.reserve(format!("batch:{}", span_identity(span, first)));
        let depth = self.depths[first];
        // The box is sized for every tool row it may show, so it is final before it is placed.
        let allowed = if expanded {
            self.options.max_calls_per_batch.min(indices.len())
        } else {
            0
        };
        let height = if expanded {
            (BATCH_HEADER + allowed as f64 * TOOL_ROW).max(COLLAPSED_HEIGHT)
        } else {
            COLLAPSED_HEIGHT
        };
        let (x, y) = self.place_node(Some(&source_id), lane, depth, (BATCH_WIDTH, height));
        let node = GraphNode {
            id: batch_id.clone(),
            kind: "toolBatch".into(),
            label: summary.label.clone(),
            session_id: session_for_span(span, lane, self.trace),
            span_id: Some(span.span_id.clone()),
            parent_id: Some(source_id.clone()),
            depth,
            lane: lane_u32(lane),
            x,
            y,
            width: BATCH_WIDTH,
            height,
            duration_ms: summary.total_duration_ms,
            tokens: summary.tokens.clone(),
            expandable: true,
            expanded,
            children: Vec::new(),
            content_ref: summary.content_ref.clone(),
            error_type: summary.error_type.clone(),
        };
        if !self.push_placed(node) {
            self.dropped = self.dropped.saturating_add(extra_drops);
            return;
        }
        for &index in &indices {
            self.span_node_ids[index] = Some(batch_id.clone());
        }
        let mut children = Vec::new();
        if expanded {
            for (offset, &index) in indices.iter().take(allowed).enumerate() {
                let tool = &self.trace.spans[index];
                let tool_id = self.reserve(format!("tool:{}", span_identity(tool, index)));
                let node = GraphNode {
                    id: tool_id.clone(),
                    kind: "tool".into(),
                    label: tool.tool_name.clone().unwrap_or_else(|| tool.name.clone()),
                    session_id: session_for_span(tool, lane, self.trace),
                    span_id: Some(tool.span_id.clone()),
                    parent_id: Some(batch_id.clone()),
                    depth: depth.saturating_add(1),
                    lane: lane_u32(lane),
                    x: x + 24.0,
                    y: y + 64.0 + offset as f64 * TOOL_ROW,
                    width: 180.0,
                    height: 48.0,
                    duration_ms: tool.duration_ms,
                    tokens: tool.tokens.clone(),
                    expandable: false,
                    expanded: false,
                    children: Vec::new(),
                    content_ref: tool.content_ref.clone(),
                    error_type: tool.error_type.clone(),
                };
                if self.push_node(node) {
                    self.span_node_ids[index] = Some(tool_id.clone());
                    children.push(tool_id);
                }
            }
            let omitted = indices.len().saturating_sub(allowed);
            self.dropped = self.dropped.saturating_add(omitted as u32);
        }
        if let Some(&position) = self.node_index.get(&batch_id) {
            self.nodes[position].children = children;
        }
        self.batches.push(BatchPlan {
            id: batch_id,
            source: source_id,
            target: target_id,
            span_indices: indices,
            summary,
        });
    }

    pub(super) fn link_children(&mut self) {
        let links: Vec<(String, String)> = self
            .nodes
            .iter()
            .filter_map(|node| {
                node.parent_id
                    .as_ref()
                    .map(|parent| (parent.clone(), node.id.clone()))
            })
            .collect();
        for (parent, child) in links {
            if let Some(&position) = self.node_index.get(&parent) {
                if !self.nodes[position].children.contains(&child) {
                    self.nodes[position].children.push(child);
                }
            }
        }
        // Subagent groups grow to hold their nested spans. Session headers keep their fixed size:
        // their children sit in the row below, so growing them would overlap the first row.
        for node in &mut self.nodes {
            if node.kind == "subagent" && !node.children.is_empty() {
                node.height = node
                    .height
                    .max(BATCH_HEADER + node.children.len() as f64 * TOOL_ROW);
            }
        }
    }

    pub(super) fn edges(&self) -> Vec<GraphEdge> {
        self.batches
            .iter()
            .map(|batch| {
                let call_count = u32::try_from(batch.span_indices.len()).unwrap_or(u32::MAX);
                let divisor = self.options.max_calls_per_batch.max(1) as f64;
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
            .collect()
    }

    pub(super) fn reserve(&mut self, base: String) -> String {
        reserve(base, &mut self.used_ids)
    }

    pub(super) fn push_node(&mut self, node: GraphNode) -> bool {
        if self.nodes.len() >= self.options.max_nodes {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        self.node_index.insert(node.id.clone(), self.nodes.len());
        self.nodes.push(node);
        true
    }
}

fn tool_drop_count(expanded: bool, calls: usize) -> u32 {
    let tools = if expanded { calls } else { 0 };
    u32::try_from(tools).unwrap_or(u32::MAX)
}

pub(super) fn summarize_batch(spans: &[TraceSpan], indices: &[usize]) -> BatchSummary {
    let mut total_duration_ms = 0u64;
    let mut error_count = 0u32;
    let mut tokens = None;
    let mut names = BTreeSet::new();
    let mut content_ref = None;
    let mut error_type = None;
    for &index in indices {
        if let Some(span) = spans.get(index) {
            total_duration_ms = total_duration_ms.saturating_add(span.duration_ms);
            if span.error_type.is_some() {
                error_count = error_count.saturating_add(1);
            }
            add_tokens(&mut tokens, span.tokens.as_ref());
            if let Some(name) = &span.tool_name {
                names.insert(name.clone());
            }
            if content_ref.is_none() {
                content_ref = span.content_ref.clone();
            }
            if error_type.is_none() {
                error_type = span.error_type.clone();
            }
        }
    }
    let tool_names: Vec<String> = names.into_iter().take(MAX_TOOL_NAMES).collect();
    let label = match indices.len() {
        1 => tool_names
            .first()
            .cloned()
            .unwrap_or_else(|| "1 tool call".into()),
        count => format!("{count} tool calls"),
    };
    BatchSummary {
        total_duration_ms,
        error_count,
        tokens,
        tool_names,
        label,
        content_ref,
        error_type,
    }
}
