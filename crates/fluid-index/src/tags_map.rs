//! The architectural map: what to draw for a set of roots and expanded containers (ADR-0081).
//!
//! Pure over the [`MapGraph`] kept per Model generation, so a request costs the size of the map, not
//! of the Model. Containment mode draws the roots and the children of every expanded container, and
//! lifts each relation to the nearest drawn node (Model's `quotient` idea, over the display tree). Tag
//! mode draws one node per tag and sums the relations between their members.

use std::collections::{BTreeMap, HashMap, HashSet};

use fluid_core::{
    StructureHeader, StructureState, TagsMap, TagsMapEdge, TagsMapMode, TagsMapNode,
    TagsMapRequest, TagsMapResponse,
};

use crate::{
    tags_map_by_tag::tag_nodes_and_edges, tags_map_changed::ChangeCounts,
    tags_map_effective::Effective, tags_map_graph::MapGraph, tags_map_source::TagSource,
};

/// Nodes a containment map holds; an expansion that would exceed it is left out (`capped`).
pub const MAX_MAP_NODES: usize = 1_500;
/// Roots and expanded keys read from a request.
pub const MAX_REQUEST_KEYS: usize = 5_000;
/// Id of the group that holds the entities with no tag.
pub const UNTAGGED: &str = "untagged";

/// The roots of a request: its keys that name a node (a root inside another root is dropped), or the
/// default seed.
fn roots_of(graph: &MapGraph, request: &TagsMapRequest) -> Vec<u32> {
    if request.roots.is_empty() {
        return graph.default_seed().to_vec();
    }
    let named: Vec<u32> = request
        .roots
        .iter()
        .take(MAX_REQUEST_KEYS)
        .filter_map(|key| graph.by_key.get(key).copied())
        .collect();
    let mut roots: Vec<u32> = Vec::new();
    for node in &named {
        let inside = named
            .iter()
            .any(|other| other != node && graph.contains(*other, *node));
        if !inside && !roots.contains(node) {
            roots.push(*node);
        }
    }
    roots
}

fn header(generation: &str, languages: Vec<String>) -> StructureHeader {
    StructureHeader {
        state: StructureState::Ready,
        generation: generation.to_string(),
        model_languages: languages,
        rules_source: None,
        problem: None,
    }
}

/// The answer to `request`. `source` supplies the tags, `changes` the diff of the current review.
pub fn answer(
    graph: &MapGraph,
    request: &TagsMapRequest,
    changes: &ChangeCounts,
    source: &dyn TagSource,
    generation: &str,
    languages: Vec<String>,
) -> TagsMapResponse {
    let roots = roots_of(graph, request);
    let changed_roots = graph
        .default_seed()
        .iter()
        .filter(|node| changes.subtree[**node as usize] > 0)
        .map(|node| graph.nodes[*node as usize].key.clone())
        .collect();
    let (nodes, edges, capped) = match request.mode {
        TagsMapMode::Containment => containment(graph, request, &roots, changes, source),
        TagsMapMode::Tag => Drawn::from(tag_nodes_and_edges(graph, &roots, changes, source)),
    }
    .into_parts();
    TagsMapResponse {
        header: header(generation, languages),
        map: Some(TagsMap {
            mode: request.mode,
            nodes,
            edges,
            roots: roots
                .iter()
                .map(|node| graph.nodes[*node as usize].key.clone())
                .collect(),
            changed_roots,
            capped,
        }),
    }
}

/// `(nodes, edges)` of a map and whether an expansion was left out.
struct Drawn(Vec<TagsMapNode>, Vec<TagsMapEdge>, bool);

impl Drawn {
    fn into_parts(self) -> (Vec<TagsMapNode>, Vec<TagsMapEdge>, bool) {
        (self.0, self.1, self.2)
    }
}

impl From<(Vec<TagsMapNode>, Vec<TagsMapEdge>)> for Drawn {
    fn from((nodes, edges): (Vec<TagsMapNode>, Vec<TagsMapEdge>)) -> Self {
        Self(nodes, edges, false)
    }
}

fn containment(
    graph: &MapGraph,
    request: &TagsMapRequest,
    roots: &[u32],
    changes: &ChangeCounts,
    source: &dyn TagSource,
) -> Drawn {
    let expanded: HashSet<u32> = request
        .expanded
        .iter()
        .take(MAX_REQUEST_KEYS)
        .filter_map(|key| graph.by_key.get(key).copied())
        .collect();
    // Depth-first, so a container is followed by its children.
    let mut visible: Vec<u32> = Vec::new();
    let mut capped = false;
    let mut stack: Vec<u32> = roots.iter().rev().copied().collect();
    while let Some(node) = stack.pop() {
        visible.push(node);
        let children = &graph.nodes[node as usize].children;
        if expanded.contains(&node) && !children.is_empty() {
            if visible.len() + stack.len() + children.len() > MAX_MAP_NODES {
                capped = true;
            } else {
                stack.extend(children.iter().rev());
            }
        }
    }
    let drawn: HashSet<u32> = visible.iter().copied().collect();
    let mut tags = Effective::new(graph, source, &visible);
    let nodes = visible
        .iter()
        .map(|&node| {
            let current = &graph.nodes[node as usize];
            let count = changes.subtree[node as usize];
            TagsMapNode {
                key: current.key.clone(),
                name: current.name.clone(),
                kind: current.kind.clone(),
                parent: current
                    .parent
                    .filter(|parent| drawn.contains(parent))
                    .map(|parent| graph.nodes[parent as usize].key.clone()),
                file: current.file.clone(),
                tags: tags.of(node),
                expandable: !current.children.is_empty() && !drawn.contains(&current.children[0]),
                changed: count > 0,
                changed_count: count,
                size: current.size,
            }
        })
        .collect();
    let edges = lifted_edges(graph, &drawn);
    Drawn(nodes, edges, capped)
}

/// Each relation between nodes, lifted to the nearest drawn node on both ends and summed.
fn lifted_edges(graph: &MapGraph, drawn: &HashSet<u32>) -> Vec<TagsMapEdge> {
    let mut lifted: HashMap<u32, Option<u32>> = HashMap::new();
    let mut lift = |node: u32| -> Option<u32> {
        *lifted.entry(node).or_insert_with(|| {
            let mut at = Some(node);
            while let Some(current) = at {
                if drawn.contains(&current) {
                    return Some(current);
                }
                at = graph.nodes[current as usize].parent;
            }
            None
        })
    };
    let mut weights: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for &(from, to, weight) in &graph.relations {
        let (Some(from), Some(to)) = (lift(from), lift(to)) else {
            continue;
        };
        if from == to || graph.contains(from, to) || graph.contains(to, from) {
            continue;
        }
        let slot = weights.entry((from, to)).or_default();
        *slot = slot.saturating_add(weight);
    }
    weights
        .into_iter()
        .map(|((from, to), weight)| TagsMapEdge {
            from: graph.nodes[from as usize].key.clone(),
            to: graph.nodes[to as usize].key.clone(),
            weight,
        })
        .collect()
}
