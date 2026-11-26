//! Deterministic layer × domain classification. Without `.fluid/matrix.json` a repo uses the real
//! top-level directory buckets; with one, its path rules decide. No LLM and no inferred semantics:
//! a cell assignment only records where an entity was actually found.

use std::collections::{BTreeMap, BTreeSet};

use fluid_core::{CellAssignment, CodeEntity, CodeGraph, Layer, MatrixSpec};

use crate::matrix_file::{MatrixFile, ROOT_LAYER};

/// Canonical top-level buckets, in display order. Anything else falls into `root`.
const BUCKETS: [&str; 7] = ["src", "apps", "crates", "packages", "tests", "docs", "root"];

/// `rules` holds the valid `.fluid/matrix.json` files by repo key.
pub(crate) fn build(graph: &CodeGraph, rules: &[(String, MatrixFile)]) -> MatrixSpec {
    let mut layers: BTreeMap<String, Layer> = BTreeMap::new();
    let mut domains = BTreeSet::new();
    let mut assignments = Vec::with_capacity(graph.entities.len());
    for entity in &graph.entities {
        let (layer, domain) = classify(entity, rules, &mut layers);
        domains.insert(domain.clone());
        assignments.push(CellAssignment {
            key: entity.key.clone(),
            layer,
            domain,
        });
    }
    let mut layers: Vec<Layer> = layers.into_values().collect();
    layers.sort_by(|left, right| (left.order, &left.id).cmp(&(right.order, &right.id)));
    MatrixSpec {
        layers,
        domains: domains.into_iter().collect(),
        assignments,
    }
}

fn classify(
    entity: &CodeEntity,
    rules: &[(String, MatrixFile)],
    layers: &mut BTreeMap<String, Layer>,
) -> (String, String) {
    let repo = repo_of(entity);
    let file = rules
        .iter()
        .find(|(key, _)| *key == repo)
        .map(|(_, file)| file);
    let Some(file) = file else {
        let bucket = bucket_of(entity.file.as_deref());
        let order = BUCKETS
            .iter()
            .position(|b| *b == bucket)
            .unwrap_or(BUCKETS.len()) as u32;
        layers.entry(bucket.clone()).or_insert_with(|| Layer {
            id: bucket.clone(),
            label: bucket.clone(),
            order,
        });
        return (bucket, repo);
    };
    let relative = entity
        .file
        .as_deref()
        .and_then(|path| path.split_once('/'))
        .map_or("", |(_, tail)| tail);
    let (id, label, order) = match file.layer_of(relative) {
        Some(rule) => (rule.id.clone(), rule.label.clone(), rule.order),
        None => {
            let after_all = file.layers.iter().map(|l| l.order).max().unwrap_or(0) + 1;
            (ROOT_LAYER.to_string(), ROOT_LAYER.to_string(), after_all)
        }
    };
    layers.entry(id.clone()).or_insert(Layer {
        id: id.clone(),
        label,
        order,
    });
    (id, file.domain_of(&repo, relative))
}

fn bucket_of(file: Option<&str>) -> String {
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

fn repo_of(entity: &CodeEntity) -> String {
    entity
        .file
        .as_deref()
        .and_then(|file| file.split('/').next())
        .or_else(|| entity.key.split_once("::").map(|(repo, _)| repo))
        .unwrap_or("root")
        .to_string()
}
