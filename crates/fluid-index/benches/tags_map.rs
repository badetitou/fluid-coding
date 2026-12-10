//! Budget for the architectural map on this repository's full Model (ADR-0081).
//!
//! `tags_map_build` is the once-per-generation pass (containment tree, lifted relations); the three
//! answers are what a request costs once it is cached: every crate collapsed, one crate expanded
//! (the first click), and the tag view. Run: `cargo bench -p fluid-index --bench tags_map`.
//! Budget: build under 150 ms, each answer under 20 ms.

use criterion::{Criterion, criterion_group, criterion_main};
use fluid_core::{TagsMapMode, TagsMapRequest};
use fluid_index::{ChangeCounts, CrateTagSource, MapGraph, ModelIndex, tags_map_answer};
use std::path::PathBuf;

fn tags_map(c: &mut Criterion) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let index = ModelIndex::build(&root).expect("model");
    let graph = MapGraph::build(index.model(), &root);
    eprintln!(
        "tags_map: {} entities, {} nodes, {} crates, {} node relations",
        index.model().entity_count(),
        graph.nodes.len(),
        graph.crates.len(),
        graph.relations.len()
    );
    let changes = ChangeCounts::none(&graph);
    let crate_key = graph
        .crates
        .iter()
        .max_by_key(|node| graph.nodes[**node as usize].size)
        .map(|node| graph.nodes[*node as usize].key.clone())
        .expect("a crate");
    let ask = |mode, expanded: Vec<String>| {
        let request = TagsMapRequest {
            roots: Vec::new(),
            expanded,
            mode,
        };
        tags_map_answer(
            &graph,
            &request,
            &changes,
            &CrateTagSource,
            "bench",
            Vec::new(),
        )
    };
    c.bench_function("tags_map_build", |b| {
        b.iter(|| MapGraph::build(index.model(), &root));
    });
    c.bench_function("tags_map_answer_collapsed", |b| {
        b.iter(|| ask(TagsMapMode::Containment, Vec::new()));
    });
    c.bench_function("tags_map_answer_one_crate_expanded", |b| {
        b.iter(|| ask(TagsMapMode::Containment, vec![crate_key.clone()]));
    });
    c.bench_function("tags_map_answer_by_tag", |b| {
        b.iter(|| ask(TagsMapMode::Tag, Vec::new()));
    });
}

criterion_group!(benches, tags_map);
criterion_main!(benches);
