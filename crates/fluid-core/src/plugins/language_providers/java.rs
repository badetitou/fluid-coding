//! Java static provider.

use super::{Relations, Scan, Symbols, graph_manifest};
use crate::plugins::PluginError;
use crate::plugins::language::{
    EdgeMap, LanguagePlugin, after_keyword, call_edges, code_line, edge_values, entity, ident,
    implements_list, insert_edge, java_method,
};
use crate::{CodeEntity, EntityKind, LanguageProvider, RelationKind};
use std::collections::BTreeSet;

/// Java keys use the file path plus optional nesting: `<path>#<Class>#<method>`.
#[derive(Debug, Default)]
pub struct JavaProvider;
impl LanguagePlugin for JavaProvider {
    fn manifest(&self) -> LanguageProvider {
        graph_manifest("java-static", "Java", &["java"])
    }
    fn symbols(&self, path: &str, src: &str) -> Result<Symbols, PluginError> {
        Ok(scan_java(path, src).0)
    }
    fn relations(&self, path: &str, src: &str) -> Result<Relations, PluginError> {
        Ok(scan_java(path, src).1)
    }
}

fn scan_java(path: &str, source: &str) -> Scan {
    let lines: Vec<&str> = source.lines().map(code_line).collect();
    let package = lines
        .iter()
        .find_map(|line| after_keyword(line, "package"))
        .map(|rest| rest.trim_end_matches(';').trim().to_owned());
    let mut entities = Vec::new();
    let mut owners = vec![None; lines.len()];
    let mut declarations = BTreeSet::new();
    let mut methods = Vec::new();
    let mut edges = EdgeMap::new();
    let mut class = String::new();
    let mut owner: Option<String> = None;
    if let Some(name) = &package {
        entities.push(CodeEntity::local(
            format!("package:{name}"),
            EntityKind::Namespace,
            name,
        ));
    }
    for (index, text) in lines.iter().enumerate() {
        if text.is_empty() {
            continue;
        }
        let end_column = text.len() as u32 + 1;
        let declaration = after_keyword(text, "class")
            .and_then(ident)
            .or_else(|| after_keyword(text, "interface").and_then(ident));
        if let Some(name) = declaration {
            class = name.to_owned();
            let key = format!("{path}#{class}");
            let kind = if text.contains("interface ") {
                EntityKind::Interface
            } else {
                EntityKind::Class
            };
            let mut item = entity(path, "java", &class, kind, index + 1, end_column, None);
            item.key.clone_from(&key);
            item.parent_key = package.as_ref().map(|name| format!("package:{name}"));
            entities.push(item);
            for parent in after_keyword(text, "extends")
                .map(|rest| rest.split(',').filter_map(ident).collect::<Vec<_>>())
                .unwrap_or_default()
            {
                let to = format!("{path}#{parent}");
                insert_edge(&mut edges, key.clone(), to, RelationKind::Extends);
            }
            for iface in implements_list(text) {
                insert_edge(
                    &mut edges,
                    key.clone(),
                    format!("{path}#{iface}"),
                    RelationKind::Implements,
                );
            }
            owner = Some(key);
            owners[index] = owner.clone();
            declarations.insert(index);
            continue;
        }
        if let Some(name) = java_method(text, &class) {
            let key = format!("{path}#{class}#{name}");
            let mut item = entity(
                path,
                "java",
                name,
                EntityKind::Method,
                index + 1,
                end_column,
                owner.clone(),
            );
            item.key.clone_from(&key);
            entities.push(item);
            methods.push(name.to_owned());
            owner = Some(key);
            owners[index] = owner.clone();
            declarations.insert(index);
            continue;
        }
        owners[index] = owner.clone();
    }
    let mut relations = call_edges(&lines, &owners, &methods, &declarations, |name| {
        format!("{path}#{class}#{name}")
    });
    relations.extend(edge_values(edges));
    (entities, relations)
}
