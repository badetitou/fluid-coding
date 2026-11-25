//! Built-in static language providers composed from the shared text-scanning helpers in `language`.

use super::{
    PluginError,
    language::{
        EdgeMap, LanguagePlugin, after_keyword, call_edges, code_line, edge_values, entity,
        graph_capabilities, ident, implements_list, insert_edge, java_method, static_manifest,
        tonel_class, tonel_package, tonel_selector,
    },
};
use crate::{
    CodeEntity, CodeRelation, EntityKind, LanguageProvider, ProviderCapabilities, RelationKind,
};
use std::collections::BTreeSet;

type Scan = (Vec<CodeEntity>, Vec<CodeRelation>);
type Symbols = Vec<CodeEntity>;
type Relations = Vec<CodeRelation>;
/// Extension to provider id. Unknown extensions are left to live adapters.
pub fn classify(path: &str) -> Option<&'static str> {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let (stem, extension) = file.rsplit_once('.')?;
    if stem.is_empty() {
        return None;
    }
    match extension {
        "ts" | "tsx" => Some("typescript"),
        "js" | "jsx" => Some("javascript"),
        "java" => Some("java"),
        "st" | "tonel" => Some("pharo"),
        _ => None,
    }
}

fn graph_manifest(id: &str, label: &str, languages: &[&str]) -> LanguageProvider {
    static_manifest(id, label, languages, graph_capabilities())
}
fn symbols_only() -> ProviderCapabilities {
    ProviderCapabilities {
        symbols: true,
        ..ProviderCapabilities::default()
    }
}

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

/// Static Tonel file provider. Live Pharo (PLexus/MCP) is a separate adapter with the same trait.
/// This provider never evaluates code and never writes to an image.
#[derive(Debug, Default)]
pub struct PharoStaticProvider;
impl LanguagePlugin for PharoStaticProvider {
    fn manifest(&self) -> LanguageProvider {
        static_manifest("pharo-static", "Pharo (Tonel)", &["pharo"], symbols_only())
    }
    fn symbols(&self, path: &str, src: &str) -> Result<Symbols, PluginError> {
        Ok(scan_tonel(path, src))
    }
}

fn scan_tonel(path: &str, source: &str) -> Vec<CodeEntity> {
    let package = tonel_package(path, source);
    let mut class = tonel_class(path);
    let mut entities = Vec::new();
    for (index, raw) in source.lines().enumerate() {
        let text = code_line(raw);
        if text.is_empty() {
            continue;
        }
        let (class_part, selector_part) = if let Some(parts) = text.split_once(">>") {
            (Some(parts.0), Some(parts.1))
        } else {
            let method = text
                .strip_prefix("method:")
                .or_else(|| after_keyword(text, "method"));
            (None, method)
        };
        let Some(selector) = selector_part.and_then(tonel_selector) else {
            continue;
        };
        if let Some(part) = class_part {
            if let Some(name) = ident(part.trim().trim_matches('\'')) {
                class = name.to_owned();
            }
        }
        let mut item = entity(
            path,
            "pharo",
            selector,
            EntityKind::Method,
            index + 1,
            text.len() as u32 + 1,
            Some(format!("{package}/{class}")),
        );
        item.key = format!("{package}/{class}#{selector}");
        entities.push(item);
    }
    entities
}
/// Built-in composition list for the server/plugin host; no external registration required.
pub fn builtin_language_plugins() -> Vec<Box<dyn LanguagePlugin>> {
    vec![
        Box::new(TypeScriptProvider),
        Box::new(JavaScriptProvider),
        Box::new(JavaProvider),
        Box::new(PharoStaticProvider),
    ]
}
