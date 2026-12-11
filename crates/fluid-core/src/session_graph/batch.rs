//! Tool-batch aggregation and final graph edges.

use std::collections::BTreeSet;

use super::layout::Builder;
use super::model::{GraphNode, TokenUsage, TraceSpan};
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
        if self.pending.is_empty() {
            return;
        }
        // A batch of calls belongs to `source`: groups `source` is not in are finished.
        self.close_groups_outside(source.as_deref().or(target.as_deref()));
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
        let (box_width, box_height) = self.oriented((BATCH_WIDTH, height));
        let (x, y) = self.place_node(Some(&source_id), lane, depth, (box_width, box_height));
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
            width: box_width,
            height: box_height,
            duration_ms: summary.total_duration_ms,
            start_ms: span.start_ms,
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
                    // Rows are set in place, inside their batch, once the layout is turned (`orient`).
                    width: self.oriented((180.0, 48.0)).0,
                    height: self.oriented((180.0, 48.0)).1,
                    duration_ms: tool.duration_ms,
                    start_ms: tool.start_ms,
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
        // The edge carries the calls from the node that made them into the batch node itself.
        let _ = target_id;
        self.batches.push(BatchPlan {
            id: batch_id.clone(),
            source: source_id,
            target: batch_id,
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
        // Sub-agent groups were sized to their content when they closed (`groups`).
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
