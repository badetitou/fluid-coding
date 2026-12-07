//! The graph's caps and the show-all mode: the defaults cap, the setting lifts the caps, and the
//! answer says which one it is.

use std::fs;

use fluid_core::StructureGraph;
use structure_model::{ViewGraph, ViewNode};

use crate::{
    MAX_GRAPH_EDGES, MAX_GRAPH_NODES, ModelIndex, StructureAnalysis,
    structure_analysis::graph_options, structure_tests::repository, structure_wire,
};

fn graph_of(analysis: &StructureAnalysis) -> StructureGraph {
    analysis.graph_response().graph.expect("graph")
}

fn node(id: &str) -> ViewNode {
    ViewNode {
        id: id.into(),
        name: id.into(),
        kind: "class".into(),
        cell: "ui:misc".into(),
        file: format!("src/{id}.ts"),
        line: 1,
    }
}

#[test]
fn the_default_graph_is_capped_and_the_show_all_graph_is_not() {
    assert_eq!(graph_options(false).max_nodes, Some(MAX_GRAPH_NODES));
    assert_eq!(graph_options(false).max_edges, Some(MAX_GRAPH_EDGES));
    assert_eq!(graph_options(true).max_nodes, None);
    assert_eq!(graph_options(true).max_edges, None);
}

#[test]
fn show_all_returns_every_node_and_edge_and_its_totals_match() {
    let root = repository("graph-show-all");
    let index = ModelIndex::build(&root).expect("model");

    let capped = graph_of(&StructureAnalysis::compute(&index, "model:1", false));
    assert!(!capped.show_all_nodes);
    assert!(!capped.capped, "a two-node graph is under the default cap");

    let all = graph_of(&StructureAnalysis::compute(&index, "model:1", true));
    assert!(all.show_all_nodes);
    assert!(!all.capped);
    assert_eq!(all.nodes.len() as u32, all.total_nodes);
    assert_eq!(all.edges.len() as u32, all.total_edges);
    assert_eq!(all.nodes, capped.nodes, "the same graph, just not cut");
    assert_eq!(all.edges, capped.edges);
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_list_shorter_than_its_total_is_reported_as_capped() {
    let view = ViewGraph {
        nodes: vec![node("a")],
        edges: Vec::new(),
        total_nodes: 2,
        total_edges: 0,
    };
    let cut = structure_wire::graph(&view, false);
    assert!(cut.capped);
    assert!(!cut.show_all_nodes);
    assert_eq!((cut.total_nodes, cut.total_edges), (2, 0));

    let whole = ViewGraph {
        total_nodes: 1,
        ..view
    };
    let whole = structure_wire::graph(&whole, true);
    assert!(!whole.capped, "every node is present");
    assert!(whole.show_all_nodes);
}

#[test]
fn an_edge_cut_by_the_cap_is_capped_too() {
    let view = ViewGraph {
        nodes: vec![node("a"), node("b")],
        edges: Vec::new(),
        total_nodes: 2,
        total_edges: 1,
    };
    assert!(structure_wire::graph(&view, false).capped);
}
