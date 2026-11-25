//! Built-in static language providers composed from the shared text-scanning helpers in `language`.
//! Language ids, extensions and markers are owned by `badetitou/model` (`model-detect`); fluid is
//! the shared UI/contract layer. These providers are deterministic fallbacks for offline setup:
//! full SCIP-backed semantics (Rust via `model-lang-rust`) arrive later through typed adapters,
//! never as hard parsing dependencies here.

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
use std::collections::{BTreeMap, BTreeSet};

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
        "rs" => Some("rust"),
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
/// Conservative Rust provider: declarations only, no macro expansion, type checking or resolution.
#[derive(Debug, Default)]
pub struct RustProvider;
impl LanguagePlugin for RustProvider {
    fn manifest(&self) -> LanguageProvider {
        graph_manifest("rust-static", "Rust", &["rust"])
    }
    fn symbols(&self, path: &str, src: &str) -> Result<Symbols, PluginError> {
        Ok(scan_rust(path, src).0)
    }
    fn relations(&self, path: &str, src: &str) -> Result<Relations, PluginError> {
        Ok(scan_rust(path, src).1)
    }
}

#[derive(Clone)]
struct RustScope {
    key: String,
    owner: String,
    depth: u32,
    is_impl: bool,
}

fn rust_word<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    line.match_indices(keyword)
        .find(|(index, _)| {
            line[..*index]
                .chars()
                .next_back()
                .is_none_or(|previous| !previous.is_ascii_alphanumeric() && previous != '_')
                && !line[..*index].contains('!')
        })
        .map(|(index, _)| &line[index + keyword.len()..])
}

fn rust_after<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = rust_word(line, keyword)?;
    rest.starts_with(char::is_whitespace)
        .then(|| rest.trim_start())
}

fn rust_impl(line: &str) -> Option<(&str, Option<&str>)> {
    let rest = rust_word(line, "impl")?;
    let rest = if let Some(generic) = rest.strip_prefix('<') {
        generic
            .find('>')
            .map(|index| &generic[index + 1..])?
            .trim_start()
    } else {
        rest.strip_prefix(char::is_whitespace)?.trim_start()
    };
    if let Some((trait_name, type_name)) = rest.split_once(" for ") {
        Some((ident(type_name.trim())?, ident(trait_name.trim())))
    } else {
        Some((ident(rest)?, None))
    }
}

/// Blank comments, strings and char literals so declarations cannot be invented from their text.
fn rust_mask(line: &str, block: &mut bool) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut index = 0;
    let mut string = false;
    while index < chars.len() {
        let current = chars[index];
        let next = chars.get(index + 1).copied();
        if *block {
            if current == '*' && next == Some('/') {
                *block = false;
                out.push_str("  ");
                index += 2;
            } else {
                out.push(' ');
                index += 1;
            }
            continue;
        }
        if string {
            if current == '\\' {
                out.push_str("  ");
                index = (index + 2).min(chars.len());
            } else {
                out.push(' ');
                string = current != '"';
                index += 1;
            }
            continue;
        }
        match (current, next) {
            ('/', Some('/')) => break,
            ('/', Some('*')) => {
                *block = true;
                out.push_str("  ");
                index += 2;
            }
            ('"', _) => {
                string = true;
                out.push(' ');
                index += 1;
            }
            ('\'', Some('\\')) => {
                let end = (index + 4).min(chars.len());
                out.push_str(&" ".repeat(end - index));
                index = end;
            }
            ('\'', Some(value)) if value != '\'' && chars.get(index + 2) == Some(&'\'') => {
                out.push_str("   ");
                index += 3;
            }
            _ => {
                out.push(current);
                index += 1;
            }
        }
    }
    out
}

fn rust_key(path: &str, modules: &[String], name: &str) -> String {
    if modules.is_empty() {
        format!("{path}#{name}")
    } else {
        format!("{path}#{}#{name}", modules.join("#"))
    }
}

struct RustDecl<'a> {
    name: &'a str,
    kind: EntityKind,
    key: String,
    parent: Option<String>,
    line: usize,
    end_column: u32,
}

fn push_rust(entities: &mut Vec<CodeEntity>, path: &str, decl: RustDecl<'_>) -> String {
    let mut item = entity(
        path,
        "rust",
        decl.name,
        decl.kind,
        decl.line,
        decl.end_column,
        decl.parent,
    );
    item.key.clone_from(&decl.key);
    entities.push(item);
    decl.key
}

fn rust_is_use(text: &str) -> bool {
    let line = text.trim_start();
    line.starts_with("use ") || line.starts_with("pub use ") || line.starts_with("extern ")
}

fn scan_rust(path: &str, source: &str) -> Scan {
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
            let scope = scopes.pop().expect("scope");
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

/// Built-in composition list for the server/plugin host; no external registration required.
pub fn builtin_language_plugins() -> Vec<Box<dyn LanguagePlugin>> {
    vec![
        Box::new(TypeScriptProvider),
        Box::new(JavaScriptProvider),
        Box::new(JavaProvider),
        Box::new(RustProvider),
        Box::new(PharoStaticProvider),
    ]
}
