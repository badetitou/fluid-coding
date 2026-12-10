//! The "group by tag" map: one node per tag, edges summed over the relations of the members (ADR-0081).

use std::collections::{BTreeMap, HashMap};

use fluid_core::{TagOrigin, TagRef, TagsMapEdge, TagsMapNode};

use crate::{
    tags_map::UNTAGGED, tags_map_changed::ChangeCounts, tags_map_effective::Effective,
    tags_map_graph::MapGraph, tags_map_source::TagSource,
};

/// A tag node and what its members add up to.
struct Group {
    concept: String,
    members: u32,
    changed: u32,
}

pub(crate) fn tag_nodes_and_edges(
    graph: &MapGraph,
    roots: &[u32],
    changes: &ChangeCounts,
    source: &dyn TagSource,
) -> (Vec<TagsMapNode>, Vec<TagsMapEdge>) {
    let mut scope: Vec<u32> = Vec::new();
    let mut stack: Vec<u32> = roots.to_vec();
    while let Some(node) = stack.pop() {
        scope.push(node);
        stack.extend(&graph.nodes[node as usize].children);
    }
    let mut tags = Effective::new(graph, source, &scope);
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    let mut of_node: HashMap<u32, Vec<String>> = HashMap::new();
    for &node in &scope {
        let mut found: Vec<TagRef> = tags.of(node);
        if found.is_empty() {
            found.push(TagRef {
                tag_id: UNTAGGED.into(),
                concept_id: UNTAGGED.into(),
                origin: TagOrigin::Own,
            });
        }
        for tag in &found {
            let group = groups.entry(tag.tag_id.clone()).or_insert_with(|| Group {
                concept: tag.concept_id.clone(),
                members: 0,
                changed: 0,
            });
            group.members += 1;
            group.changed += changes.own[node as usize];
        }
        of_node.insert(node, found.into_iter().map(|tag| tag.tag_id).collect());
    }
    let mut weights: BTreeMap<(&str, &str), u32> = BTreeMap::new();
    for &(from, to, weight) in &graph.relations {
        let (Some(from), Some(to)) = (of_node.get(&from), of_node.get(&to)) else {
            continue;
        };
        for x in from {
            for y in to.iter().filter(|y| *y != x) {
                let slot = weights.entry((x.as_str(), y.as_str())).or_default();
                *slot = slot.saturating_add(weight);
            }
        }
    }
    let key = |id: &str| format!("tag:{id}");
    let mut nodes: Vec<TagsMapNode> = groups
        .iter()
        .map(|(id, group)| TagsMapNode {
            key: key(id),
            name: id.clone(),
            kind: "tag".into(),
            parent: None,
            file: None,
            tags: vec![TagRef {
                tag_id: id.clone(),
                concept_id: group.concept.clone(),
                origin: TagOrigin::Own,
            }],
            expandable: false,
            changed: group.changed > 0,
            changed_count: group.changed,
            size: group.members,
        })
        .collect();
    nodes.sort_by_key(|node| node.name == UNTAGGED);
    let edges = weights
        .into_iter()
        .map(|((from, to), weight)| TagsMapEdge {
            from: key(from),
            to: key(to),
            weight,
        })
        .collect();
    (nodes, edges)
}
