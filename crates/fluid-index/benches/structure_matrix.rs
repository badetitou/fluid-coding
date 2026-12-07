//! Budget for `classify` + `matrix` + `graph` on this repository's full Model (ADR-0063 R3).
//!
//! The Model holds every language of the repository (Rust, TypeScript, Python); Structure classifies
//! each by its own rules. Run: `cargo bench -p fluid-index --bench structure_matrix`.
//! Budget: classify + matrix + graph under 150 ms on this repository.

use criterion::{Criterion, criterion_group, criterion_main};
use fluid_index::{ModelIndex, StructureAnalysis};
use std::path::PathBuf;

fn structure_matrix(c: &mut Criterion) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let index = ModelIndex::build(&root).expect("model");
    let status = index.status("bench", None);
    let analysis = StructureAnalysis::compute(&index, "bench", false);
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
        b.iter(|| StructureAnalysis::compute(&index, "bench", false));
    });
}

criterion_group!(benches, structure_matrix);
criterion_main!(benches);
