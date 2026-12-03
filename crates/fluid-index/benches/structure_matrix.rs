//! Budget for `classify` + `matrix` + `graph` on this repository's TypeScript Model (ADR-0063 R3).
//!
//! Structure classifies one language, so the Model is built with TypeScript only (the Rust crates
//! would make it `unsupported`). Run: `cargo bench -p fluid-index --bench structure_matrix`.
//! Budget: classify + matrix + graph under 100 ms on this repository (Structure's own figure is about
//! 5 ms on 3,000 entities).

use criterion::{Criterion, criterion_group, criterion_main};
use fluid_index::{ModelIndex, ModelOptions, StructureAnalysis};
use std::path::PathBuf;

fn structure_matrix(c: &mut Criterion) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let index = ModelIndex::build_with(
        &root,
        ModelOptions {
            languages: Some(vec!["typescript".into()]),
            ..ModelOptions::default()
        },
    )
    .expect("model");
    let status = index.status("bench", None);
    let analysis = StructureAnalysis::compute(&index, "bench");
    let cells = analysis
        .matrix_response()
        .matrix
        .map_or(0, |matrix| matrix.cells.len());
    eprintln!(
        "structure_matrix: {} entities, {} relations, {} cells, state {:?}",
        status.entities,
        status.relations,
        cells,
        analysis.header().state
    );
    c.bench_function("structure_classify_matrix_graph", |b| {
        b.iter(|| StructureAnalysis::compute(&index, "bench"));
    });
}

criterion_group!(benches, structure_matrix);
criterion_main!(benches);
