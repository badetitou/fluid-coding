//! Path helpers of the map tree: where a crate starts and which file lies below a directory (ADR-0081).

use std::{collections::HashMap, path::Path};

use model_factory::{EntityKind, EntityRef, Model};

use crate::tags_map_graph::MapGraph;

const NONE: u32 = u32::MAX;

/// `dir` is `path` or lies under it.
pub(crate) fn is_under(path: &str, dir: &str) -> bool {
    dir == path
        || dir
            .strip_prefix(path)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub(crate) fn join(dir: &str, leaf: &str) -> String {
    if dir.is_empty() {
        leaf.to_string()
    } else {
        format!("{dir}/{leaf}")
    }
}

/// A file below `entity` and the number of levels down to it.
pub(crate) fn first_file_below(entity: EntityRef<'_>, levels: usize) -> Option<(String, usize)> {
    if levels > 0
        && entity.kind() == EntityKind::File
        && let Some(file) = entity.file()
    {
        return Some((file.to_string(), levels));
    }
    entity
        .children()
        .find_map(|child| first_file_below(child, levels + 1))
}

/// The `[package] name` of `<root>/<dir>/Cargo.toml`, when it is a package manifest.
pub(crate) fn package_name(root: &Path, dir: &str) -> Option<String> {
    let text = std::fs::read_to_string(root.join(dir).join("Cargo.toml")).ok()?;
    let mut in_package = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package && let Some(rest) = line.strip_prefix("name") {
            let value = rest.trim_start().strip_prefix('=')?.trim();
            let name = value.trim_matches(|c| c == '"' || c == '\'');
            return (!name.is_empty()).then(|| name.to_string());
        }
    }
    None
}

/// Aggregates the Model's relations between nodes, sums the sizes and orders children by key. Called once,
/// when `of_entity` is filled.
pub(crate) fn finalize(graph: &mut MapGraph, model: &Model) {
    let mut weights: HashMap<(u32, u32), u32> = HashMap::new();
    for relation in model.relations() {
        let from = graph.of_entity.get(relation.from().id().index());
        let to = graph.of_entity.get(relation.to().id().index());
        if let (Some(&from), Some(&to)) = (from, to)
            && from != NONE
            && to != NONE
            && from != to
        {
            let weight = u32::try_from(relation.sites().len().max(1)).unwrap_or(u32::MAX);
            let slot = weights.entry((from, to)).or_default();
            *slot = slot.saturating_add(weight);
        }
    }
    graph.relations = weights
        .into_iter()
        .map(|((from, to), weight)| (from, to, weight))
        .collect();
    graph.relations.sort_unstable();
    // Parents precede children, so one reverse pass sums the sizes.
    for index in (0..graph.nodes.len()).rev() {
        if let Some(parent) = graph.nodes[index].parent {
            let size = graph.nodes[index].size;
            graph.nodes[parent as usize].size += size;
        }
    }
    let keys: Vec<String> = graph.nodes.iter().map(|node| node.key.clone()).collect();
    let by_key = |a: &u32, b: &u32| keys[*a as usize].cmp(&keys[*b as usize]);
    for node in &mut graph.nodes {
        node.children.sort_by(by_key);
    }
    graph.crates.sort_by(by_key);
    graph.tops.sort_by(by_key);
}
