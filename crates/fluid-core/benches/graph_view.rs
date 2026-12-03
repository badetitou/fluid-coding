//! Budget check for the pure `CodeGraph` → `CodeGraphView` projection (#238): 20k entities, 60k
//! relations and a 5-layer × 40-domain spec, the scale of a large workspace. The server runs it once
//! per generation, so this is a cold-start cost, not a per-request one.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use fluid_core::{
    CellAssignment, CellIndex, CodeEntity, CodeGraph, CodeRelation, EntityKind, Layer, MatrixSpec,
    RelationKind, code_graph_view,
};

const ENTITIES: usize = 20_000;
const RELATIONS: usize = 60_000;
const LAYERS: usize = 5;
const DOMAINS: usize = 40;

fn fixture() -> (CodeGraph, MatrixSpec) {
    let entities: Vec<CodeEntity> = (0..ENTITIES)
        .map(|index| {
            let mut entity = CodeEntity::local(
                format!("sym-{index}"),
                EntityKind::Method,
                format!("method{index}"),
            );
            entity.file = Some(format!(
                "src/module{}/file{}.ts",
                index % DOMAINS,
                index % 400
            ));
            entity
        })
        .collect();
    let relations: Vec<CodeRelation> = (0..RELATIONS)
        .map(|index| {
            let from = (index * 7) % ENTITIES;
            let to = (index * 13 + 5) % ENTITIES;
            CodeRelation::new(
                format!("sym-{from}"),
                format!("sym-{to}"),
                RelationKind::Calls,
            )
        })
        .collect();
    let spec = MatrixSpec {
        layers: (0..LAYERS)
            .map(|order| Layer {
                id: format!("layer{order}"),
                label: format!("layer{order}"),
                order: order as u32,
            })
            .collect(),
        domains: (0..DOMAINS)
            .map(|domain| format!("domain{domain:02}"))
            .collect(),
        assignments: (0..ENTITIES)
            .map(|index| CellAssignment {
                key: format!("sym-{index}"),
                layer: format!("layer{}", index % LAYERS),
                domain: format!("domain{:02}", index % DOMAINS),
            })
            .collect(),
    };
    (CodeGraph::new(entities, relations), spec)
}

fn bench_projection(criterion: &mut Criterion) {
    let (graph, spec) = fixture();
    criterion.bench_function("code_graph_view_20k_entities_60k_relations", |bench| {
        bench.iter(|| {
            let cells = CellIndex::from_spec(black_box(&spec));
            black_box(code_graph_view("bench-gen", black_box(&graph), &cells))
        });
    });
}

criterion_group!(benches, bench_projection);
criterion_main!(benches);
