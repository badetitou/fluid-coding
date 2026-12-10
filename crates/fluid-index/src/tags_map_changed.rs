//! Which nodes of the architectural map the current diff touches (ADR-0081).
//!
//! The diff is `git diff <base>` of the Model root, as Structure's impact reads it. An entity is touched
//! when an added line falls in its range; a node that holds a touched child is not counted itself, so
//! a changed method counts once, not once per box around it.

use crate::{ModelIndex, structure_impact::changed_files, tags_map_graph::MapGraph};

/// Changed entities per node: those the node is itself, and those inside it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeCounts {
    pub own: Vec<u32>,
    pub subtree: Vec<u32>,
}

impl ChangeCounts {
    /// Nothing changed.
    pub fn none(graph: &MapGraph) -> Self {
        Self {
            own: vec![0; graph.nodes.len()],
            subtree: vec![0; graph.nodes.len()],
        }
    }

    /// Counts from the nodes a diff touched (repeats allowed).
    pub fn from_touched(graph: &MapGraph, touched: impl IntoIterator<Item = u32>) -> Self {
        let mut counts = Self::none(graph);
        let mut marked = vec![false; graph.nodes.len()];
        let mut below = vec![false; graph.nodes.len()];
        for node in touched {
            marked[node as usize] = true;
        }
        for node in 0..marked.len() {
            if !marked[node] {
                continue;
            }
            let mut at = graph.nodes[node].parent;
            while let Some(parent) = at {
                if std::mem::replace(&mut below[parent as usize], true) {
                    break;
                }
                at = graph.nodes[parent as usize].parent;
            }
        }
        for node in 0..marked.len() {
            counts.own[node] = u32::from(marked[node] && !below[node]);
        }
        counts.subtree.clone_from(&counts.own);
        for node in (0..marked.len()).rev() {
            if let Some(parent) = graph.nodes[node].parent {
                counts.subtree[parent as usize] += counts.subtree[node];
            }
        }
        counts
    }

    pub fn total(&self) -> u32 {
        self.own.iter().sum()
    }
}

/// The nodes the diff against `base` (`HEAD` when `None`) touches. A diff that cannot be read is logged
/// and counts as no change.
pub fn change_counts(index: &ModelIndex, graph: &MapGraph, base: Option<&str>) -> ChangeCounts {
    let base = base.unwrap_or("HEAD");
    let files = match changed_files(index.workspace(), index.root(), base) {
        Ok(files) => files,
        Err(error) => {
            tracing::warn!(base, %error, "tags map: no change set");
            return ChangeCounts::none(graph);
        }
    };
    let touched = index.model().entities().filter_map(|entity| {
        let added = files.get(entity.file()?)?;
        let range = entity.range()?;
        let hit = added
            .iter()
            .any(|line| (range.start_line + 1..=range.end_line + 1).contains(line));
        hit.then(|| graph.node_of(entity.id().index())).flatten()
    });
    ChangeCounts::from_touched(graph, touched)
}
