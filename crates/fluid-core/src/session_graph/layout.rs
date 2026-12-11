//! Pure, deterministic trace → graph layout. Parent ids are resolved once; missing parents and
//! cycles are detached instead of recursing forever. Every emitted node counts against `max_nodes`.

use std::collections::{BTreeMap, BTreeSet};

use super::batch::BatchPlan;
use super::model::{GraphNode, GraphOptions, GraphStats, SessionGraph, SessionTrace, TokenUsage};
use super::place::{LANE_ROOT_HEIGHT, LANE_ROOT_WIDTH};
use super::resolve::{
    LANE_WIDTH, assign_lanes, dimensions, first_ids, lane_totals, lane_u32, parents, reserve,
    resolve_order, resolve_roots, session_for_span, span_identity, span_kind,
};

pub(super) struct Builder<'a> {
    pub(super) trace: &'a SessionTrace,
    pub(super) options: &'a GraphOptions,
    pub(super) expanded: BTreeSet<String>,
    pub(super) lanes: Vec<usize>,
    pub(super) depths: Vec<u32>,
    pub(super) order: Vec<usize>,
    pub(super) parents: Vec<Option<usize>>,
    pub(super) lane_totals: Vec<(u64, Option<TokenUsage>)>,
    pub(super) lane_root_ids: Vec<Option<String>>,
    pub(super) span_node_ids: Vec<Option<String>>,
    pub(super) used_ids: BTreeSet<String>,
    pub(super) node_index: BTreeMap<String, usize>,
    pub(super) nodes: Vec<GraphNode>,
    /// Indices into `nodes` of top-level nodes; their positions are final once placed.
    pub(super) placed: Vec<usize>,
    pub(super) pending: Vec<usize>,
    pub(super) batches: Vec<BatchPlan>,
    pub(super) dropped: u32,
    /// Indices into `nodes` of the sub-agent groups whose content is still being placed.
    pub(super) open_groups: Vec<usize>,
}

pub fn build_session_graph(trace: &SessionTrace, options: &GraphOptions) -> SessionGraph {
    let sessions = trace.sessions.clone();
    let mut used_ids = BTreeSet::new();
    let lane_root_ids = sessions
        .iter()
        .enumerate()
        .map(|(lane, session)| {
            let base = if session.id.trim().is_empty() {
                format!("session:lane-{lane}")
            } else {
                format!("session:{}", session.id)
            };
            Some(reserve(base, &mut used_ids))
        })
        .collect();

    let session_by_id = first_ids(sessions.iter().map(|s| (s.id.as_str(), 0)));
    let conversation_by_id = first_ids(
        sessions
            .iter()
            .filter(|s| s.conversation_id.is_some())
            .map(|s| (s.conversation_id.as_deref().unwrap_or(""), 0)),
    );
    let mut parents = parents(&trace.spans);
    let roots = resolve_roots(&mut parents);
    let (order, depths) = resolve_order(&trace.spans, &parents, &roots);
    let lanes = assign_lanes(trace, &session_by_id, &conversation_by_id, &parents, &roots);
    let lane_totals = lane_totals(trace, &lanes, sessions.len());

    let mut builder = Builder::new(
        trace,
        options,
        Layout {
            lane_root_ids,
            lanes,
            depths,
            order,
            parents,
            lane_totals,
            used_ids,
        },
    );
    builder.add_span_nodes();
    builder.link_children();
    builder.orient();

    let total_duration_ms = trace
        .spans
        .iter()
        .fold(0u64, |sum, span| sum.saturating_add(span.duration_ms));
    let tool_call_count = trace
        .spans
        .iter()
        .filter(|span| span.operation == "execute_tool")
        .fold(0u32, |sum, _| sum.saturating_add(1));
    let edges = builder.edges();
    let stats = GraphStats {
        node_count: builder.nodes.len(),
        edge_count: edges.len(),
        tool_call_count,
        total_duration_ms,
        dropped_nodes: builder.dropped,
    };
    SessionGraph {
        sessions,
        nodes: builder.nodes,
        edges,
        stats,
        direction: options.direction,
    }
}

/// Precomputed layout facts handed to the builder.
struct Layout {
    lane_root_ids: Vec<Option<String>>,
    lanes: Vec<usize>,
    depths: Vec<u32>,
    order: Vec<usize>,
    parents: Vec<Option<usize>>,
    lane_totals: Vec<(u64, Option<TokenUsage>)>,
    used_ids: BTreeSet<String>,
}

impl<'a> Builder<'a> {
    fn new(trace: &'a SessionTrace, options: &'a GraphOptions, layout: Layout) -> Self {
        let Layout {
            lane_root_ids,
            lanes,
            depths,
            order,
            parents,
            lane_totals,
            used_ids,
        } = layout;
        let mut builder = Self {
            trace,
            options,
            expanded: options.expanded.iter().cloned().collect(),
            lanes,
            depths,
            order,
            parents,
            lane_totals,
            lane_root_ids,
            span_node_ids: vec![None; trace.spans.len()],
            used_ids,
            node_index: BTreeMap::new(),
            nodes: Vec::new(),
            placed: Vec::new(),
            pending: Vec::new(),
            batches: Vec::new(),
            dropped: 0,
            open_groups: Vec::new(),
        };
        builder.add_lane_nodes();
        builder
    }

    fn add_lane_nodes(&mut self) {
        let count = self.lane_root_ids.len();
        for lane in 0..count {
            let id = self.lane_root_ids[lane].clone().unwrap_or_default();
            let session = &self.trace.sessions[lane];
            let (duration, tokens) = self.lane_totals.get(lane).cloned().unwrap_or_default();
            let size = self.oriented((LANE_ROOT_WIDTH, LANE_ROOT_HEIGHT));
            let (x, y) = self.free_spot(lane as f64 * LANE_WIDTH, 0.0, size);
            let node = GraphNode {
                id: id.clone(),
                kind: "session".into(),
                label: session.title.clone(),
                session_id: session.id.clone(),
                span_id: None,
                parent_id: None,
                depth: 0,
                lane: lane_u32(lane),
                x,
                y,
                width: size.0,
                height: size.1,
                duration_ms: duration,
                start_ms: session.start_ms,
                tokens,
                expandable: false,
                expanded: false,
                children: Vec::new(),
                content_ref: None,
                error_type: None,
            };
            let added = self.push_placed(node);
            if !added {
                self.lane_root_ids[lane] = None;
            }
        }
    }

    fn add_span_nodes(&mut self) {
        let lanes = self.lane_root_ids.len().max(1);
        for lane in 0..lanes {
            let ordered: Vec<usize> = self
                .order
                .iter()
                .copied()
                .filter(|&index| self.lanes.get(index) == Some(&lane))
                .collect();
            let mut anchor = self.lane_root_ids.get(lane).cloned().flatten();
            for index in ordered {
                let Some(span) = self.trace.spans.get(index) else {
                    continue;
                };
                if span.operation == "execute_tool" {
                    anchor = self.leave_subagent(lane, anchor, index);
                    self.pending.push(index);
                    continue;
                }
                // The calls made since the last node belong to it; they are placed first, so a
                // group they sit in is still open.
                self.flush_batch(lane, anchor.clone(), None);
                let parent_node = self
                    .parents
                    .get(index)
                    .copied()
                    .flatten()
                    .and_then(|parent| self.span_node_ids.get(parent).cloned().flatten());
                let owner = parent_node
                    .clone()
                    .or_else(|| self.lane_root_ids.get(lane).cloned().flatten());
                self.close_groups_outside(owner.as_deref());
                let id = self.reserve(format!("span:{}", span_identity(span, index)));
                let kind = span_kind(span, parent_node.is_some());
                let (width, height) = self.oriented(dimensions(kind));
                let anchor_id = parent_node
                    .clone()
                    .or_else(|| self.lane_root_ids.get(lane).cloned().flatten());
                let (x, y) = self.place_node(
                    anchor_id.as_deref(),
                    lane,
                    self.depths[index],
                    (width, height),
                );
                let node = GraphNode {
                    id: id.clone(),
                    kind: kind.into(),
                    label: if span.name.is_empty() {
                        span.operation.clone()
                    } else {
                        span.name.clone()
                    },
                    session_id: session_for_span(span, lane, self.trace),
                    span_id: Some(span.span_id.clone()),
                    parent_id: parent_node
                        .or_else(|| self.lane_root_ids.get(lane).cloned().flatten()),
                    depth: self.depths[index],
                    lane: lane_u32(lane),
                    x,
                    y,
                    width,
                    height,
                    duration_ms: span.duration_ms,
                    start_ms: span.start_ms,
                    tokens: span.tokens.clone(),
                    expandable: false,
                    expanded: false,
                    children: Vec::new(),
                    content_ref: span.content_ref.clone(),
                    error_type: span.error_type.clone(),
                };
                let added = self.push_placed(node);
                if added {
                    self.span_node_ids[index] = Some(id.clone());
                    if kind == "subagent" {
                        self.open_group(&id);
                    }
                    anchor = Some(id);
                }
            }
            self.flush_batch(lane, anchor.clone(), anchor);
            self.close_groups_outside(None);
        }
    }

    /// A call made after a sub-agent returned belongs to the caller, not to the sub-agent: the
    /// sub-agent's own calls are closed into its batch and the anchor moves back to the call's
    /// parent. Without this every later call of the turn would be counted inside the sub-agent.
    fn leave_subagent(
        &mut self,
        lane: usize,
        anchor: Option<String>,
        index: usize,
    ) -> Option<String> {
        let Some(current) = anchor.as_deref() else {
            return anchor;
        };
        let in_subagent = self
            .node_index
            .get(current)
            .is_some_and(|&position| self.nodes[position].kind == "subagent");
        let parent_node = self
            .parents
            .get(index)
            .copied()
            .flatten()
            .and_then(|parent| self.span_node_ids.get(parent).cloned().flatten());
        if !in_subagent || parent_node.as_deref() == Some(current) {
            return anchor;
        }
        self.flush_batch(lane, anchor.clone(), anchor.clone());
        parent_node.or_else(|| self.lane_root_ids.get(lane).cloned().flatten())
    }
}
