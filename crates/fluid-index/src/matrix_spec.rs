//! Deterministic layer × domain classification from the real directory structure. No LLM and no
//! inferred semantics: a cell assignment only records where an entity was actually found.

use std::collections::BTreeSet;

use fluid_core::{CellAssignment, CodeGraph, Layer, MatrixSpec};

/// Canonical top-level buckets, in display order. Anything else falls into `root`.
const BUCKETS: [&str; 7] = ["src", "apps", "crates", "packages", "tests", "docs", "root"];

pub(crate) fn build(graph: &CodeGraph) -> MatrixSpec {
    let mut used_layers = BTreeSet::new();
    let mut domains = BTreeSet::new();
    for entity in &graph.entities {
        used_layers.insert(layer_of(entity.file.as_deref()));
        domains.insert(domain_of(entity));
    }
    let layers = BUCKETS
        .iter()
        .enumerate()
        .filter(|(_, bucket)| used_layers.contains(**bucket))
        .map(|(order, bucket)| Layer {
            id: (*bucket).to_string(),
            label: (*bucket).to_string(),
            order: order as u32,
        })
        .collect();
    let assignments = graph
        .entities
        .iter()
        .map(|entity| CellAssignment {
            key: entity.key.clone(),
            layer: layer_of(entity.file.as_deref()),
            domain: domain_of(entity),
        })
        .collect();
    MatrixSpec {
        layers,
        domains: domains.into_iter().collect(),
        assignments,
    }
}

fn layer_of(file: Option<&str>) -> String {
    let bucket = file
        .and_then(|file| file.split_once('/'))
        .and_then(|(_, tail)| tail.split('/').next())
        .unwrap_or("root");
    if BUCKETS[..6].contains(&bucket) {
        bucket.to_string()
    } else {
        "root".to_string()
    }
}

fn domain_of(entity: &fluid_core::CodeEntity) -> String {
    entity
        .file
        .as_deref()
        .and_then(|file| file.split('/').next())
        .or_else(|| entity.key.split_once("::").map(|(repo, _)| repo))
        .unwrap_or("root")
        .to_string()
}
