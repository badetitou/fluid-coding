//! Structure's matrix and view graph mapped to the wire types of `fluid-core` (ADR-0063 R3).

use fluid_core::{
    StructureCell, StructureEdge, StructureEdgeGroup, StructureEdgeTarget, StructureGraph,
    StructureKindEdge, StructureLayer, StructureMatrix, StructureNode,
};
use structure_model::{Matrix, ViewGraph};

use crate::model_index::clamp;

/// Nodes kept in the graph answer; `totalNodes` still counts all of them.
pub const MAX_GRAPH_NODES: usize = 5_000;
/// Edges kept in the graph answer; `totalEdges` still counts all of them.
pub const MAX_GRAPH_EDGES: usize = 30_000;

pub(crate) fn matrix(matrix: &Matrix) -> StructureMatrix {
    let group = |group: &structure_model::EdgeGroup| StructureEdgeGroup {
        from: clamp(group.from),
        targets: group
            .targets
            .iter()
            .map(|(to, weight)| StructureEdgeTarget {
                to: clamp(*to),
                weight: *weight,
            })
            .collect(),
    };
    StructureMatrix {
        layers: matrix
            .layers
            .iter()
            .map(|layer| StructureLayer {
                id: layer.id.as_str().to_string(),
                label: layer.label.clone(),
                order: layer.order,
            })
            .collect(),
        domains: matrix.domains.clone(),
        cells: matrix
            .cells
            .iter()
            .map(|cell| StructureCell {
                id: cell.id.clone(),
                layer: cell.layer.as_str().to_string(),
                domain: cell.domain.clone(),
                size: clamp(cell.size),
                members: cell.members.clone(),
            })
            .collect(),
        edges: matrix.edges.iter().map(group).collect(),
        kind_edges: matrix
            .kind_edges
            .iter()
            .map(|edge| StructureKindEdge {
                from: clamp(edge.from),
                to: clamp(edge.to),
                kind: edge.kind.clone(),
                weight: edge.weight,
            })
            .collect(),
        placed: clamp(matrix.cells.iter().map(|cell| cell.size).sum()),
    }
}

pub(crate) fn graph(graph: &ViewGraph) -> StructureGraph {
    StructureGraph {
        nodes: graph
            .nodes
            .iter()
            .map(|node| StructureNode {
                key: node.id.clone(),
                name: node.name.clone(),
                kind: node.kind.to_string(),
                cell: node.cell.clone(),
                file: node.file.clone(),
                line: node.line,
            })
            .collect(),
        edges: graph
            .edges
            .iter()
            .map(|edge| StructureEdge {
                from: edge.from.clone(),
                to: edge.to.clone(),
                kind: edge.kind.clone(),
                weight: edge.weight,
            })
            .collect(),
        total_nodes: clamp(graph.total_nodes),
        total_edges: clamp(graph.total_edges),
    }
}
