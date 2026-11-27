//! Sub-agent groups hold everything their sub-agent did. Spans are laid out depth first, so a
//! group's whole subtree is placed right after the group itself: while it is open its content is
//! placed inside its box, and the box ignores it for collisions. It closes as soon as a node outside
//! it is about to be placed; it then grows to fit its content and, if it now covers another node,
//! moves right with everything in it.

use std::collections::BTreeSet;

use super::layout::Builder;
use super::model::LayoutDirection;

/// Room between a group's edge and its content; the header (kind, label, breadcrumb) sits on top.
pub(super) const GROUP_PAD: f64 = 16.0;
pub(super) const GROUP_HEADER: f64 = 96.0;

impl<'a> Builder<'a> {
    /// Opens the group a sub-agent node was just placed as.
    pub(super) fn open_group(&mut self, id: &str) {
        if let Some(&position) = self.node_index.get(id) {
            self.open_groups.push(position);
        }
    }

    /// Closes every open group `parent` is not inside; `None` closes them all.
    pub(super) fn close_groups_outside(&mut self, parent: Option<&str>) {
        while let Some(&group) = self.open_groups.last() {
            let id = self.nodes[group].id.clone();
            if parent.is_some_and(|parent| self.is_within(parent, &id)) {
                return;
            }
            self.open_groups.pop();
            self.fit_group(group);
        }
    }

    /// Where a node anchored on an open group starts: inside the box, under its header.
    pub(super) fn group_slot(&self, anchor: &str) -> Option<(f64, f64)> {
        let &position = self.node_index.get(anchor)?;
        if !self.open_groups.contains(&position) {
            return None;
        }
        let group = &self.nodes[position];
        // The header is on top of the box once it is turned, so it is on the main axis here only
        // when the tree grows down.
        Some(match self.options.direction {
            LayoutDirection::Down => (group.x + GROUP_PAD, group.y + GROUP_HEADER),
            LayoutDirection::Right => (group.x + GROUP_HEADER, group.y + GROUP_PAD),
        })
    }

    pub(super) fn is_open_group(&self, position: usize) -> bool {
        self.open_groups.contains(&position)
    }

    /// True when `id` is `group` or sits under it.
    fn is_within(&self, id: &str, group: &str) -> bool {
        let mut current = Some(id.to_string());
        for _ in 0..256 {
            let Some(node) = current.take() else {
                return false;
            };
            if node == group {
                return true;
            }
            current = self
                .node_index
                .get(&node)
                .and_then(|&position| self.nodes[position].parent_id.clone());
        }
        false
    }

    fn fit_group(&mut self, group: usize) {
        let id = self.nodes[group].id.clone();
        // Tool rows sit inside their batch, which already counts.
        let members: Vec<usize> = (group + 1..self.nodes.len())
            .filter(|&index| self.nodes[index].kind != "tool")
            .filter(|&index| self.is_within(&self.nodes[index].id, &id))
            .collect();
        if members.is_empty() {
            return;
        }
        let (x, y) = (self.nodes[group].x, self.nodes[group].y);
        let right = members
            .iter()
            .map(|&index| self.nodes[index].x + self.nodes[index].width)
            .fold(x, f64::max);
        let bottom = members
            .iter()
            .map(|&index| self.nodes[index].y + self.nodes[index].height)
            .fold(y, f64::max);
        let node = &mut self.nodes[group];
        node.width = node.width.max(right - x + GROUP_PAD);
        node.height = node.height.max(bottom - y + GROUP_PAD);
        let size = (node.width, node.height);
        let mut exclude: BTreeSet<usize> = members.iter().copied().collect();
        exclude.insert(group);
        exclude.extend(self.open_groups.iter().copied());
        let (free_x, _) = self.free_spot_excluding(x, y, size, &exclude);
        let shift = free_x - x;
        if shift > 0.0 {
            let id = self.nodes[group].id.clone();
            for index in group..self.nodes.len() {
                if self.is_within(&self.nodes[index].id, &id) {
                    self.nodes[index].x += shift;
                }
            }
        }
    }

    /// A box's (width, height) in the frame the layout is computed in: the tree always grows
    /// along y there, so growing right swaps the two until `orient` turns the result.
    pub(super) fn oriented(&self, (width, height): (f64, f64)) -> (f64, f64) {
        match self.options.direction {
            LayoutDirection::Down => (width, height),
            LayoutDirection::Right => (height, width),
        }
    }

    /// Turns a right-growing layout into real coordinates. Tool rows keep their place as a list
    /// down their batch, whichever way the tree grows.
    pub(super) fn orient(&mut self) {
        if self.options.direction == LayoutDirection::Down {
            return;
        }
        for node in &mut self.nodes {
            std::mem::swap(&mut node.x, &mut node.y);
            std::mem::swap(&mut node.width, &mut node.height);
        }
        for index in 0..self.nodes.len() {
            if self.nodes[index].kind != "tool" {
                continue;
            }
            let batch = self.nodes[index]
                .parent_id
                .as_deref()
                .and_then(|id| self.node_index.get(id))
                .map(|&position| (self.nodes[position].x, self.nodes[position].y));
            if let Some((bx, by)) = batch {
                let row = &mut self.nodes[index];
                let (dx, dy) = (row.x - bx, row.y - by);
                row.x = bx + dy;
                row.y = by + dx;
            }
        }
    }
}
