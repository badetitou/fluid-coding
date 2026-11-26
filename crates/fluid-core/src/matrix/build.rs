use super::types::{default_lens, *};
use crate::model::{CodeGraph, CodeRelation};
use std::collections::{BTreeMap, HashSet};

pub fn cell_id(layer: &str, domain: &str) -> String {
    format!("{layer}:{domain}")
}

/// Build the layer × domain quotient and its weighted edges. Pure and deterministic.
pub fn build_matrix(graph: &CodeGraph, spec: &MatrixSpec, generation: &str) -> CodeMatrix {
    let layers: HashSet<&str> = spec.layers.iter().map(|layer| layer.id.as_str()).collect();
    let domains: HashSet<&str> = spec.domains.iter().map(String::as_str).collect();
    let index = CellIndex::from_spec(spec);

    let mut symbols: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut unassigned = 0usize;
    for entity in &graph.entities {
        let Some(cell) = index.cell_of(&entity.key) else {
            unassigned += 1;
            continue;
        };
        let (layer, domain) = split_cell(cell);
        symbols
            .entry((layer.to_string(), domain.to_string()))
            .or_default()
            .push(entity.key.clone());
    }

    let mut edges: BTreeMap<(String, String), u32> = BTreeMap::new();
    for relation in &graph.relations {
        add_edge(&index, relation, &mut edges);
    }

    let mut cells = Vec::with_capacity(spec.layers.len() * spec.domains.len());
    for layer in &spec.layers {
        for domain in &spec.domains {
            let mut keys = symbols
                .get(&(layer.id.clone(), domain.clone()))
                .cloned()
                .unwrap_or_default();
            keys.sort();
            cells.push(MatrixCell {
                id: cell_id(&layer.id, domain),
                layer: layer.id.clone(),
                domain: domain.clone(),
                size: keys.len() as u32,
                symbol_keys: keys,
            });
        }
    }

    let mut warnings = Vec::new();
    if unassigned > 0 {
        warnings.push(format!("{unassigned} entities are not classified"));
    }
    let invalid_assignments = spec
        .assignments
        .iter()
        .filter(|assignment| {
            !layers.contains(assignment.layer.as_str())
                || !domains.contains(assignment.domain.as_str())
        })
        .count();
    if invalid_assignments > 0 {
        warnings.push(format!(
            "{invalid_assignments} assignments reference an unknown layer or domain"
        ));
    }

    let edges = edges
        .into_iter()
        .map(|((from, to), weight)| MatrixEdge { from, to, weight })
        .collect::<Vec<_>>();

    CodeMatrix {
        generation: generation.to_string(),
        lens: default_lens(),
        layers: spec.layers.clone(),
        domains: spec.domains.clone(),
        cells,
        stats: Some(MatrixStats {
            files: graph.files().len() as u32,
            symbols: graph.entities.len() as u32,
            edges: edges.len() as u32,
            elapsed_ms: None,
        }),
        edges,
        warnings,
    }
}

fn add_edge(
    index: &CellIndex,
    relation: &CodeRelation,
    edges: &mut BTreeMap<(String, String), u32>,
) {
    let Some(from) = index.cell_of(&relation.from) else {
        return;
    };
    let Some(to) = index.cell_of(&relation.to) else {
        return;
    };
    if from == to {
        return;
    }
    *edges.entry((from.to_string(), to.to_string())).or_insert(0) += relation.weight.max(1);
}

fn split_cell(cell: &str) -> (&str, &str) {
    cell.split_once(':').unwrap_or((cell, ""))
}
