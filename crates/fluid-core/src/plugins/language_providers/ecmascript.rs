//! TypeScript and JavaScript static providers.

use super::{Relations, Scan, Symbols, graph_manifest};
use crate::plugins::PluginError;
use crate::plugins::language::{
    EdgeMap, LanguagePlugin, after_keyword, call_edges, code_line, edge_values, entity, ident,
    implements_list, insert_edge,
};
use crate::{EntityKind, LanguageProvider, RelationKind};
use std::collections::BTreeSet;

/// TypeScript declarations and relations, recognized with conservative line scanning.
#[derive(Debug, Default)]
pub struct TypeScriptProvider;
impl LanguagePlugin for TypeScriptProvider {
    fn manifest(&self) -> LanguageProvider {
        graph_manifest("typescript-static", "TypeScript", &["typescript", "tsx"])
    }
    fn symbols(&self, path: &str, src: &str) -> Result<Symbols, PluginError> {
        Ok(scan_ecmascript(path, src, true).0)
    }
    fn relations(&self, path: &str, src: &str) -> Result<Relations, PluginError> {
        Ok(scan_ecmascript(path, src, true).1)
    }
}

/// JavaScript declarations and relations; interfaces are a TypeScript-only construct.
#[derive(Debug, Default)]
pub struct JavaScriptProvider;
impl LanguagePlugin for JavaScriptProvider {
    fn manifest(&self) -> LanguageProvider {
        graph_manifest("javascript-static", "JavaScript", &["javascript", "jsx"])
    }
    fn symbols(&self, path: &str, src: &str) -> Result<Symbols, PluginError> {
        Ok(scan_ecmascript(path, src, false).0)
    }
    fn relations(&self, path: &str, src: &str) -> Result<Relations, PluginError> {
        Ok(scan_ecmascript(path, src, false).1)
    }
}

fn scan_ecmascript(path: &str, source: &str, interfaces: bool) -> Scan {
    let language = ["javascript", "typescript"][usize::from(interfaces)];
    let lines: Vec<&str> = source.lines().map(code_line).collect();
    let mut entities = Vec::new();
    let mut names = Vec::new();
    let mut owners = vec![None; lines.len()];
    let mut declarations = BTreeSet::new();
    let mut current: Option<String> = None;
    let mut edges = EdgeMap::new();
    for (index, text) in lines.iter().enumerate() {
        if text.is_empty() {
            continue;
        }
        let end_column = text.len() as u32 + 1;
        let mut add = |name: &str, kind: EntityKind, parent: Option<String>| {
            let item = entity(path, language, name, kind, index + 1, end_column, parent);
            let key = item.key.clone();
            entities.push(item);
            key
        };
        if let Some(name) = after_keyword(text, "class").and_then(ident) {
            let key = add(name, EntityKind::Class, None);
            for iface in implements_list(text) {
                let to = format!("{path}#{iface}");
                insert_edge(&mut edges, key.clone(), to, RelationKind::Implements);
            }
            current = Some(key.clone());
            owners[index] = Some(key);
            declarations.insert(index);
            continue;
        }
        let interface = interfaces
            .then(|| after_keyword(text, "interface").and_then(ident))
            .flatten();
        if let Some(name) = interface {
            owners[index] = Some(add(name, EntityKind::Interface, None));
            declarations.insert(index);
            continue;
        }
        let callable = after_keyword(text, "function").and_then(ident).or_else(|| {
            after_keyword(text, "const")
                .and_then(ident)
                .filter(|_| text.contains("=>"))
        });
        if let Some(name) = callable {
            let key = add(name, EntityKind::Method, current.clone());
            names.push(name.to_owned());
            owners[index] = Some(key);
            declarations.insert(index);
            continue;
        }
        owners[index] = current.clone();
    }

    let mut relations = call_edges(&lines, &owners, &names, &declarations, |name| {
        format!("{path}#{name}")
    });
    relations.extend(edge_values(edges));
    (entities, relations)
}
