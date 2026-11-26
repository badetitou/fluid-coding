//! Rust declaration scanner.

use super::Scan;
use super::rust::{
    RustDecl, RustScope, push_rust, rust_after, rust_impl, rust_is_use, rust_key, rust_mask,
};
use crate::plugins::language::{EdgeMap, call_edges, code_line, edge_values, ident, insert_edge};
use crate::{EntityKind, RelationKind};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn scan_rust(path: &str, source: &str) -> Scan {
    let mut block = false;
    let lines: Vec<String> = source
        .lines()
        .map(|raw| code_line(&rust_mask(raw, &mut block)).to_owned())
        .collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut entities = Vec::new();
    let mut owners = vec![None; lines.len()];
    let mut names = Vec::new();
    let mut name_keys = BTreeMap::new();
    let mut declarations = BTreeSet::new();
    let mut edges = EdgeMap::new();
    let mut modules: Vec<String> = Vec::new();
    let mut scopes: Vec<RustScope> = Vec::new();
    let mut types = BTreeMap::new();
    let mut traits = BTreeMap::new();
    let mut depth = 0u32;
    for (index, text) in lines.iter().enumerate() {
        let (line, end_column) = (index + 1, text.len() as u32 + 1);
        let (opens, closes) = (
            text.matches('{').count() as u32,
            text.matches('}').count() as u32,
        );
        let parent = scopes.last().map(|scope| scope.key.clone());
        let mut declared = false;
        if !rust_is_use(text) {
            if let Some(name) = rust_after(text, "mod").and_then(ident) {
                let key = push_rust(
                    &mut entities,
                    path,
                    RustDecl {
                        name,
                        kind: EntityKind::Namespace,
                        key: rust_key(path, &modules, name),
                        parent,
                        line,
                        end_column,
                    },
                );
                declarations.insert(index);
                owners[index] = Some(key.clone());
                if opens > 0 {
                    modules.push(name.to_owned());
                    scopes.push(RustScope {
                        key: key.clone(),
                        owner: key,
                        depth: depth + 1,
                        is_impl: false,
                    });
                }
                declared = true;
            } else if let Some((keyword, name)) = ["struct", "enum", "union", "trait"]
                .into_iter()
                .find_map(|keyword| {
                    rust_after(text, keyword)
                        .and_then(ident)
                        .map(|name| (keyword, name))
                })
            {
                let kind = if keyword == "trait" {
                    EntityKind::Interface
                } else {
                    EntityKind::Class
                };
                let key = push_rust(
                    &mut entities,
                    path,
                    RustDecl {
                        name,
                        kind,
                        key: rust_key(path, &modules, name),
                        parent,
                        line,
                        end_column,
                    },
                );
                if keyword == "trait" {
                    traits.insert(name.to_owned(), key.clone());
                } else {
                    types.insert(name.to_owned(), key.clone());
                }
                declarations.insert(index);
                owners[index] = Some(key);
                declared = true;
            } else if text.starts_with("impl") {
                if let Some((type_name, trait_name)) = rust_impl(text) {
                    let type_key = types
                        .get(type_name)
                        .cloned()
                        .unwrap_or_else(|| rust_key(path, &modules, type_name));
                    if let Some(trait_name) = trait_name {
                        let trait_key = traits
                            .get(trait_name)
                            .cloned()
                            .unwrap_or_else(|| rust_key(path, &modules, trait_name));
                        insert_edge(
                            &mut edges,
                            type_key.clone(),
                            trait_key,
                            RelationKind::Implements,
                        );
                    }
                    types
                        .entry(type_name.to_owned())
                        .or_insert_with(|| type_key.clone());
                    if opens > 0 {
                        scopes.push(RustScope {
                            key: type_key.clone(),
                            owner: type_key.clone(),
                            depth: depth + 1,
                            is_impl: true,
                        });
                    }
                    declarations.insert(index);
                    owners[index] = Some(type_key);
                    declared = true;
                }
            } else if let Some(name) = rust_after(text, "fn").and_then(ident) {
                let key = scopes.last().filter(|scope| scope.is_impl).map_or_else(
                    || rust_key(path, &modules, name),
                    |scope| format!("{}#{name}", scope.key),
                );
                push_rust(
                    &mut entities,
                    path,
                    RustDecl {
                        name,
                        kind: EntityKind::Method,
                        key: key.clone(),
                        parent,
                        line,
                        end_column,
                    },
                );
                if let Some(scope) = scopes.last_mut().filter(|scope| scope.is_impl) {
                    scope.owner.clone_from(&key);
                }
                names.push(name.to_owned());
                name_keys.entry(name.to_owned()).or_insert(key.clone());
                declarations.insert(index);
                owners[index] = Some(key);
                declared = true;
            }
        }
        if !declared {
            owners[index] = scopes.last().map(|scope| {
                if scope.is_impl {
                    scope.owner.clone()
                } else {
                    scope.key.clone()
                }
            });
        }
        depth = depth.saturating_add(opens).saturating_sub(closes);
        while scopes.last().is_some_and(|scope| depth < scope.depth) {
            let Some(scope) = scopes.pop() else { break };
            if !scope.is_impl {
                modules.pop();
            }
        }
    }
    let mut relations = call_edges(&refs, &owners, &names, &declarations, |name| {
        name_keys
            .get(name)
            .cloned()
            .unwrap_or_else(|| format!("{path}#{name}"))
    });
    relations.extend(edge_values(edges));
    (entities, relations)
}
