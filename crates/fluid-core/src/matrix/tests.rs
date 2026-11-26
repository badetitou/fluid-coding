use super::*;
use crate::model::{CodeEntity, CodeGraph, CodeRelation, EntityKind, RelationKind};

fn fixture() -> (CodeGraph, MatrixSpec) {
    let graph = CodeGraph::new(
        vec![
            CodeEntity::local("store", EntityKind::Class, "TagStore"),
            CodeEntity::local("service", EntityKind::Class, "TagService"),
            CodeEntity::local("server", EntityKind::Class, "WorkspaceServer"),
            CodeEntity::local("orphan", EntityKind::Class, "Unclassified"),
        ],
        vec![
            CodeRelation::new("service", "store", RelationKind::Calls),
            CodeRelation::new("server", "service", RelationKind::Calls),
            CodeRelation::new("service", "store", RelationKind::Calls),
        ],
    );
    let spec = MatrixSpec {
        layers: vec![
            Layer {
                id: "entry".into(),
                label: "entry".into(),
                order: 0,
            },
            Layer {
                id: "business".into(),
                label: "business".into(),
                order: 1,
            },
            Layer {
                id: "persistence".into(),
                label: "persistence".into(),
                order: 2,
            },
        ],
        domains: vec!["workspace".into(), "tags".into()],
        assignments: vec![
            CellAssignment {
                key: "server".into(),
                layer: "entry".into(),
                domain: "workspace".into(),
            },
            CellAssignment {
                key: "service".into(),
                layer: "business".into(),
                domain: "tags".into(),
            },
            CellAssignment {
                key: "store".into(),
                layer: "persistence".into(),
                domain: "tags".into(),
            },
        ],
    };
    (graph, spec)
}

#[test]
fn builds_cells_with_symbols_and_weighted_edges() {
    let (graph, spec) = fixture();
    let matrix = build_matrix(&graph, &spec, "g1");

    assert_eq!(matrix.cells.len(), 6);
    let business_tags = matrix
        .cells
        .iter()
        .find(|cell| cell.id == "business:tags")
        .expect("cell");
    assert_eq!(business_tags.size, 1);
    assert_eq!(business_tags.symbol_keys, vec!["service"]);

    let edge = matrix
        .edges
        .iter()
        .find(|edge| edge.from == "business:tags" && edge.to == "persistence:tags")
        .expect("edge");
    assert_eq!(edge.weight, 2);
    assert_eq!(matrix.stats.as_ref().map(|stats| stats.symbols), Some(4));
    assert!(matrix.warnings.iter().any(|w| w.contains("not classified")));
}

#[test]
fn ignores_edges_inside_a_cell() {
    let (graph, spec) = fixture();
    let mut graph = graph;
    graph
        .relations
        .push(CodeRelation::new("service", "service", RelationKind::Calls));
    let matrix = build_matrix(&graph, &spec, "g1");
    assert!(
        matrix
            .edges
            .iter()
            .all(|edge| edge.from != "business:tags" || edge.to != "business:tags")
    );
}
