//! The `CodeGraph` as the Structure graph tab draws it (#238, ADR-0003).
//!
//! Every entity becomes a node carrying its matrix cell id (`<layer>:<domain>`, the same identity the
//! matrix and `/api/impact` use), and every relation becomes an index pair into `nodes`. The client
//! draws and filters this; it never recomputes it. Pure: no I/O, so the server builds it once per
//! generation and the same code compiles for `wasm32`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::matrix::CellIndex;
use crate::model::{CodeGraph, EntityKind, RelationKind};

/// The graph served to the Structure graph tab for one generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CodeGraphView {
    pub generation: String,
    pub nodes: Vec<CodeGraphNode>,
    pub edges: Vec<CodeGraphEdge>,
    /// Relations with an endpoint that is not an entity of the graph. They cannot be drawn and are
    /// counted here instead of dropped silently.
    pub unresolved_edges: u32,
}

/// One entity of the graph, with the cell it belongs to and its degrees over the resolved edges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CodeGraphNode {
    pub key: String,
    pub name: String,
    pub kind: EntityKind,
    pub file: Option<String>,
    /// Start line of the entity, in the unit the provider reports it.
    pub line: Option<u32>,
    /// `<layer>:<domain>` of the matrix cell, or `None` when the spec does not assign the entity.
    pub cell: Option<String>,
    pub external: bool,
    pub in_degree: u32,
    pub out_degree: u32,
}

/// A relation between two nodes, by their index in `nodes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CodeGraphEdge {
    pub from: u32,
    pub to: u32,
    pub kind: RelationKind,
}

/// Projects the graph onto nodes and index edges. Duplicate entity keys keep every node; a relation
/// resolves to the first node with its key.
pub fn code_graph_view(generation: &str, graph: &CodeGraph, cells: &CellIndex) -> CodeGraphView {
    let mut position: HashMap<&str, u32> = HashMap::with_capacity(graph.entities.len());
    let mut nodes: Vec<CodeGraphNode> = Vec::with_capacity(graph.entities.len());
    for (index, entity) in graph.entities.iter().enumerate() {
        position.entry(entity.key.as_str()).or_insert(index as u32);
        nodes.push(CodeGraphNode {
            key: entity.key.clone(),
            name: entity.name.clone(),
            kind: entity.kind,
            file: entity.file.clone(),
            line: entity.range.map(|range| range.start_line),
            cell: cells.cell_of(&entity.key).map(str::to_owned),
            external: entity.external,
            in_degree: 0,
            out_degree: 0,
        });
    }

    let mut edges = Vec::with_capacity(graph.relations.len());
    let mut unresolved_edges = 0u32;
    for relation in &graph.relations {
        let (Some(&from), Some(&to)) = (
            position.get(relation.from.as_str()),
            position.get(relation.to.as_str()),
        ) else {
            unresolved_edges += 1;
            continue;
        };
        nodes[from as usize].out_degree += 1;
        nodes[to as usize].in_degree += 1;
        edges.push(CodeGraphEdge {
            from,
            to,
            kind: relation.kind,
        });
    }

    CodeGraphView {
        generation: generation.to_owned(),
        nodes,
        edges,
        unresolved_edges,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrix::{CellAssignment, Layer, MatrixSpec};
    use crate::model::{CodeEntity, CodeRelation, SourceRange};

    fn spec() -> MatrixSpec {
        MatrixSpec {
            layers: vec![Layer {
                id: "business".into(),
                label: "business".into(),
                order: 0,
            }],
            domains: vec!["tags".into()],
            assignments: vec![CellAssignment {
                key: "service".into(),
                layer: "business".into(),
                domain: "tags".into(),
            }],
        }
    }

    fn graph() -> CodeGraph {
        let mut service = CodeEntity::local("service", EntityKind::Class, "TagService");
        service.file = Some("src/tags.ts".into());
        service.range = Some(SourceRange::new(4, 0, 9, 1));
        CodeGraph::new(
            vec![
                service,
                CodeEntity::local("store", EntityKind::Class, "TagStore"),
            ],
            vec![
                CodeRelation::new("store", "service", RelationKind::Calls),
                CodeRelation::new("service", "store", RelationKind::Calls),
                CodeRelation::new("service", "missing", RelationKind::Imports),
            ],
        )
    }

    #[test]
    fn every_entity_is_a_node_with_its_cell_and_location() {
        let view = code_graph_view("gen-1", &graph(), &CellIndex::from_spec(&spec()));
        assert_eq!(view.generation, "gen-1");
        assert_eq!(view.nodes.len(), 2);
        let service = &view.nodes[0];
        assert_eq!(service.cell.as_deref(), Some("business:tags"));
        assert_eq!(service.file.as_deref(), Some("src/tags.ts"));
        assert_eq!(service.line, Some(4));
        assert_eq!(view.nodes[1].cell, None);
        assert_eq!(view.nodes[1].line, None);
    }

    #[test]
    fn relations_become_index_edges_and_degrees_count_them() {
        let view = code_graph_view("gen-1", &graph(), &CellIndex::from_spec(&spec()));
        assert_eq!(
            view.edges,
            vec![
                CodeGraphEdge {
                    from: 1,
                    to: 0,
                    kind: RelationKind::Calls
                },
                CodeGraphEdge {
                    from: 0,
                    to: 1,
                    kind: RelationKind::Calls
                },
            ]
        );
        assert_eq!((view.nodes[0].in_degree, view.nodes[0].out_degree), (1, 1));
        assert_eq!((view.nodes[1].in_degree, view.nodes[1].out_degree), (1, 1));
    }

    #[test]
    fn a_relation_to_an_unknown_entity_is_counted_not_dropped_silently() {
        let view = code_graph_view("gen-1", &graph(), &CellIndex::from_spec(&spec()));
        assert_eq!(view.unresolved_edges, 1);
    }

    #[test]
    fn an_empty_graph_projects_to_an_empty_view() {
        let view = code_graph_view("gen-0", &CodeGraph::default(), &CellIndex::default());
        assert!(view.nodes.is_empty());
        assert!(view.edges.is_empty());
        assert_eq!(view.unresolved_edges, 0);
    }

    #[test]
    fn the_view_round_trips_through_json_in_camel_case() {
        let view = code_graph_view("gen-1", &graph(), &CellIndex::from_spec(&spec()));
        let json = serde_json::to_value(&view).expect("serialize");
        assert!(json["nodes"][0].get("inDegree").is_some());
        assert_eq!(json["unresolvedEdges"], 1);
        let back: CodeGraphView = serde_json::from_value(json).expect("deserialize");
        assert_eq!(back, view);
    }

    /// The shared wire fixture is read by this test and by `packages/contracts`; both must agree on
    /// its invariants (`docs/contracts/code-graph-view.md`).
    #[test]
    fn the_shared_fixture_parses_and_keeps_its_invariants() {
        const FIXTURE: &str = include_str!("../../../fixtures/contracts/code-graph-view.json");
        let view: CodeGraphView = serde_json::from_str(FIXTURE).expect("fixture");
        let count = view.nodes.len() as u32;
        assert!(
            view.edges
                .iter()
                .all(|edge| edge.from < count && edge.to < count)
        );
        let out_total: u32 = view.nodes.iter().map(|node| node.out_degree).sum();
        let in_total: u32 = view.nodes.iter().map(|node| node.in_degree).sum();
        assert_eq!(out_total as usize, view.edges.len());
        assert_eq!(in_total as usize, view.edges.len());
    }
}
