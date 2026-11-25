//! Miller-column listing for the code page: packages (directories of indexed files), the classes of
//! one package, and the methods of one class. Pure: no file reads here; the server adds source lines.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{CodeGraph, EntityKind, TagIndex, TagValue};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MillerPackage {
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MillerEntry {
    pub key: String,
    pub name: String,
    pub file: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MillerListing {
    pub packages: Vec<MillerPackage>,
    pub selected_package: Option<String>,
    pub classes: Vec<MillerEntry>,
    pub selected_class: Option<String>,
    pub methods: Vec<MillerEntry>,
}

/// Directory of a repo-prefixed file key, e.g. `model/src/a.rs` → `model/src`.
fn package_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn flat_tags(tags: &TagIndex, key: &str) -> Vec<String> {
    let Some(assignment) = tags.get(key) else {
        return Vec::new();
    };
    assignment
        .tags
        .values()
        .flat_map(|value| match value {
            TagValue::One(text) => vec![text.clone()],
            TagValue::Many(items) => items.clone(),
        })
        .collect()
}

fn entry(entity: &crate::CodeEntity, tags: &TagIndex) -> MillerEntry {
    MillerEntry {
        key: entity.key.clone(),
        name: entity.name.clone(),
        file: entity.file.clone().unwrap_or_default(),
        tags: flat_tags(tags, &entity.key),
    }
}

pub fn miller_listing(
    graph: &CodeGraph,
    tags: &TagIndex,
    package: Option<&str>,
    class_key: Option<&str>,
) -> MillerListing {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for entity in &graph.entities {
        if let Some(file) = entity.file.as_deref() {
            *counts.entry(package_of(file)).or_default() += 1;
        }
    }
    let packages: Vec<MillerPackage> = counts
        .iter()
        .map(|(name, count)| MillerPackage {
            name: (*name).to_string(),
            count: *count,
        })
        .collect();

    let selected_package = package
        .filter(|name| counts.contains_key(name))
        .map(str::to_string)
        .or_else(|| packages.first().map(|package| package.name.clone()));

    let mut classes: Vec<MillerEntry> = graph
        .entities
        .iter()
        .filter(|entity| {
            matches!(
                entity.kind,
                EntityKind::Class | EntityKind::Interface | EntityKind::Trait
            ) && entity.file.as_deref().map(package_of) == selected_package.as_deref()
                && selected_package.is_some()
        })
        .map(|entity| entry(entity, tags))
        .collect();
    classes.sort_by(|left, right| left.name.cmp(&right.name));

    let selected_class = class_key
        .filter(|key| classes.iter().any(|class| class.key == *key))
        .map(str::to_string)
        .or_else(|| classes.first().map(|class| class.key.clone()));

    let mut methods: Vec<MillerEntry> = graph
        .entities
        .iter()
        .filter(|entity| {
            entity.kind == EntityKind::Method
                && entity.parent_key.is_some()
                && entity.parent_key == selected_class
        })
        .map(|entity| entry(entity, tags))
        .collect();
    methods.sort_by(|left, right| left.name.cmp(&right.name));

    MillerListing {
        packages,
        selected_package,
        classes,
        selected_class,
        methods,
    }
}
