//! Top-level node placement. A node takes the first free spot at or after its wanted position, so a
//! node placed earlier never moves when a live trace grows, and the same trace always gets the same
//! layout. Nodes nested inside a tool batch are positioned by their batch and are not placed here.

use std::collections::BTreeSet;

use super::layout::Builder;
use super::model::GraphNode;
use super::resolve::{LANE_WIDTH, Y_STEP};

/// Horizontal and vertical room kept between placed top-level nodes.
pub(super) const GAP_X: f64 = 32.0;
pub(super) const GAP_Y: f64 = 32.0;

/// Width and height of the session header node that roots each lane.
pub(super) const LANE_ROOT_WIDTH: f64 = 260.0;
pub(super) const LANE_ROOT_HEIGHT: f64 = 80.0;

impl<'a> Builder<'a> {
    /// Wanted position for a node one row below its depth, and never above its anchor's bottom edge.
    /// Without an anchor the node starts its lane column at the top of the lane.
    pub(super) fn place_node(
        &self,
        anchor: Option<&str>,
        lane: usize,
        depth: u32,
        size: (f64, f64),
    ) -> (f64, f64) {
        if let Some(slot) = anchor.and_then(|id| self.group_slot(id)) {
            return self.free_spot(slot.0, slot.1, size);
        }
        let mut x = lane as f64 * LANE_WIDTH;
        let mut y = f64::from(depth.saturating_add(1)) * Y_STEP;
        if let Some(parent) = anchor
            .and_then(|id| self.node_index.get(id))
            .map(|&index| &self.nodes[index])
        {
            x = parent.x;
            y = y.max(parent.y + parent.height + GAP_Y);
        }
        self.free_spot(x, y, size)
    }

    /// Moves `x` right past each placed node the box would touch until the box is free. An open
    /// sub-agent group does not count: its content is being placed inside it.
    pub(super) fn free_spot(&self, x: f64, y: f64, size: (f64, f64)) -> (f64, f64) {
        let open: BTreeSet<usize> = self
            .placed
            .iter()
            .copied()
            .filter(|&index| self.is_open_group(index))
            .collect();
        self.free_spot_excluding(x, y, size, &open)
    }

    pub(super) fn free_spot_excluding(
        &self,
        mut x: f64,
        y: f64,
        size: (f64, f64),
        exclude: &BTreeSet<usize>,
    ) -> (f64, f64) {
        loop {
            let next = self
                .placed
                .iter()
                .filter(|index| !exclude.contains(index))
                .map(|&index| &self.nodes[index])
                .find(|node| collides(node, x, y, size))
                .map(|node| node.x + node.width + GAP_X);
            match next {
                Some(next_x) => x = next_x,
                None => return (x, y),
            }
        }
    }

    /// Stores a placed top-level node. Its size must already be final, since it never moves again.
    pub(super) fn push_placed(&mut self, node: GraphNode) -> bool {
        if !self.push_node(node) {
            return false;
        }
        self.placed.push(self.nodes.len() - 1);
        true
    }
}

fn collides(node: &GraphNode, x: f64, y: f64, (width, height): (f64, f64)) -> bool {
    x < node.x + node.width + GAP_X
        && node.x < x + width + GAP_X
        && y < node.y + node.height + GAP_Y
        && node.y < y + height + GAP_Y
}
