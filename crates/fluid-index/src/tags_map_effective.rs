//! Tags of a map node: its own, then those of its containers as `inherited` (ADR-0081).

use std::collections::{HashMap, HashSet};

use fluid_core::{TagOrigin, TagRef};

use crate::{tags_map_graph::MapGraph, tags_map_source::TagSource};

/// Tags of a node: its own, then those of its containers, as `inherited`.
pub(crate) struct Effective<'a> {
    graph: &'a MapGraph,
    own: HashMap<String, Vec<TagRef>>,
    inherits: bool,
    memo: HashMap<u32, Vec<TagRef>>,
}

impl<'a> Effective<'a> {
    /// Resolves the tags of `nodes` and of everything that contains them.
    pub(crate) fn new(graph: &'a MapGraph, source: &dyn TagSource, nodes: &[u32]) -> Self {
        let mut keys: HashSet<&str> = HashSet::new();
        for node in nodes {
            let mut at = Some(*node);
            while let Some(current) = at {
                if !keys.insert(graph.nodes[current as usize].key.as_str()) {
                    break;
                }
                at = graph.nodes[current as usize].parent;
            }
        }
        let keys: Vec<&str> = keys.into_iter().collect();
        Self {
            graph,
            own: source.resolve(&keys),
            inherits: source.inherits(),
            memo: HashMap::new(),
        }
    }

    pub(crate) fn of(&mut self, node: u32) -> Vec<TagRef> {
        if let Some(known) = self.memo.get(&node) {
            return known.clone();
        }
        let graph = self.graph;
        let current = &graph.nodes[node as usize];
        let mut tags = self.own.get(&current.key).cloned().unwrap_or_default();
        if let (true, Some(parent)) = (self.inherits, current.parent) {
            for tag in self.of(parent) {
                if !tags.iter().any(|known| known.tag_id == tag.tag_id) {
                    tags.push(TagRef {
                        origin: TagOrigin::Inherited,
                        ..tag
                    });
                }
            }
        }
        self.memo.insert(node, tags.clone());
        tags
    }
}
