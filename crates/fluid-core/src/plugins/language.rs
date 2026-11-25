use super::{CURRENT_CONTRACT_VERSION, PluginError, PluginHost, PluginManifest, PluginRuntime};
use crate::{
    CodeEntity, CodeRelation, EntityKind, LanguageProvider, ProviderCapabilities, ProviderMode,
    RelationKind, SourceRange,
};
use std::collections::{BTreeMap, BTreeSet};

/// A language plugin turns source text into the shared graph vocabulary. Static providers run in
/// core/WASM; live providers (Pharo via MCP, LSP bridges) implement the same seam in upper layers.
pub trait LanguagePlugin: Send + Sync {
    fn manifest(&self) -> LanguageProvider;

    fn descriptor(&self) -> PluginManifest {
        let provider = self.manifest();
        PluginManifest {
            id: provider.id.clone(),
            label: provider.label.clone(),
            kind: super::PluginKind::Language,
            version: "0.1.0".into(),
            capabilities: vec!["symbols".into(), "relations".into()],
            config: provider.config.clone(),
            runtime: PluginRuntime::Native,
            host: PluginHost::Server,
            entry: String::new(),
            permissions: Vec::new(),
            slots: Vec::new(),
            contract_version: CURRENT_CONTRACT_VERSION,
        }
    }

    fn symbols(&self, path: &str, source: &str) -> Result<Vec<CodeEntity>, PluginError>;

    fn relations(&self, _path: &str, _source: &str) -> Result<Vec<CodeRelation>, PluginError> {
        Ok(Vec::new())
    }
}

// Conservative helpers for the static providers in `language_providers`: text scanning only, no
// regex engine, parser, filesystem, process or panics on arbitrary input.

pub(super) fn graph_capabilities() -> ProviderCapabilities {
    ProviderCapabilities {
        symbols: true,
        relations: true,
        impact: true,
        eval: true,
        ..ProviderCapabilities::default()
    }
}

pub(super) fn static_manifest(
    id: &str,
    label: &str,
    languages: &[&str],
    capabilities: ProviderCapabilities,
) -> LanguageProvider {
    LanguageProvider {
        id: id.into(),
        label: label.into(),
        languages: languages
            .iter()
            .map(|language| (*language).into())
            .collect(),
        mode: ProviderMode::Static,
        capabilities,
        config: None,
    }
}

pub(super) fn entity(
    path: &str,
    language: &str,
    name: &str,
    kind: EntityKind,
    line: usize,
    end_column: u32,
    parent: Option<String>,
) -> CodeEntity {
    let mut result = CodeEntity::local(format!("{path}#{name}"), kind, name);
    result.language = Some(language.into());
    result.file = Some(path.into());
    result.range = Some(SourceRange::new(line as u32, 1, line as u32, end_column));
    result.parent_key = parent;
    result
}

pub(super) fn code_line(raw: &str) -> &str {
    let line = raw.trim();
    if line.starts_with("//") || line.starts_with("/*") || line.starts_with('*') {
        ""
    } else {
        line
    }
}

fn is_ident_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_' || character == '$'
}

pub(super) fn after_keyword<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    line.match_indices(keyword)
        .find(|(index, _)| {
            line[..*index]
                .chars()
                .next_back()
                .is_none_or(|previous| !is_ident_char(previous))
                && line[*index + keyword.len()..].starts_with(char::is_whitespace)
        })
        .map(|(index, _)| line[index + keyword.len()..].trim_start())
}

pub(super) fn ident(text: &str) -> Option<&str> {
    let text = text.trim().trim_start_matches(['\'', '"']);
    let end = text
        .find(|character: char| !is_ident_char(character))
        .unwrap_or(text.len());
    let name = &text[..end];
    (!name.is_empty() && !name.as_bytes()[0].is_ascii_digit()).then_some(name)
}

pub(super) fn implements_list(text: &str) -> Vec<&str> {
    after_keyword(text, "implements")
        .map(|rest| rest.split(',').filter_map(ident).collect())
        .unwrap_or_default()
}

/// Deterministic edge set: `RelationKind` has no `Ord`, so the key includes its debug name.
pub(super) type EdgeMap = BTreeMap<String, CodeRelation>;

pub(super) fn insert_edge(edges: &mut EdgeMap, from: String, to: String, kind: RelationKind) {
    let relation = CodeRelation::new(from, to, kind);
    let id = format!("{}|{}|{:?}", relation.from, relation.to, relation.kind);
    edges.insert(id, relation);
}

pub(super) fn edge_values(edges: EdgeMap) -> Vec<CodeRelation> {
    edges.into_values().collect()
}

pub(super) fn call_edges(
    lines: &[&str],
    owners: &[Option<String>],
    names: &[String],
    declarations: &BTreeSet<usize>,
    key: impl Fn(&str) -> String,
) -> Vec<CodeRelation> {
    let mut result = EdgeMap::new();
    for (index, line) in lines.iter().enumerate() {
        if declarations.contains(&index) {
            continue;
        }
        let Some(from) = owners.get(index).and_then(Option::as_ref) else {
            continue;
        };
        for name in names {
            if line.contains(&format!("{name}(")) {
                insert_edge(&mut result, from.clone(), key(name), RelationKind::Calls);
            }
        }
    }
    edge_values(result)
}

const JAVA_SKIP: &str =
    "case catch class do else for if interface new return super switch this throw try while";

pub(super) fn java_method<'a>(text: &'a str, class: &str) -> Option<&'a str> {
    let before = text.split_once('(')?.0.trim_end();
    if before.contains(['=', '.']) {
        return None;
    }
    if before
        .split_whitespace()
        .any(|token| JAVA_SKIP.split(' ').any(|word| word == token))
    {
        return None;
    }
    let name = before.split_whitespace().last()?;
    if ident(name) != Some(name) || (before == name && name != class) {
        return None;
    }
    Some(name)
}

pub(super) fn quoted_after(text: &str, marker: &str) -> Option<String> {
    let rest = text.split_once(marker)?.1;
    let start = rest.find('\'')? + 1;
    let end = rest[start..].find('\'')? + start;
    Some(rest[start..end].trim().to_owned())
}

pub(super) fn tonel_package(path: &str, source: &str) -> String {
    let fallback = path
        .rsplit_once(['/', '\\'])
        .map_or("pharo", |(parent, _)| parent);
    source
        .lines()
        .find_map(|line| quoted_after(line, "#category"))
        .unwrap_or_else(|| {
            if fallback.is_empty() {
                "pharo".into()
            } else {
                fallback.replace('\\', "/")
            }
        })
}

pub(super) fn tonel_class(path: &str) -> String {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    file.strip_suffix(".class.st")
        .or_else(|| file.strip_suffix(".tonel"))
        .or_else(|| file.strip_suffix(".st"))
        .unwrap_or(file)
        .to_owned()
}

pub(super) fn tonel_selector(text: &str) -> Option<&str> {
    let text = text.trim();
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'))
        .unwrap_or(text.len());
    let selector = &text[..end];
    (!selector.is_empty() && !selector.starts_with(':')).then_some(selector)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::language_providers::{
        JavaProvider, JavaScriptProvider, PharoStaticProvider, RustProvider, TypeScriptProvider,
        builtin_language_plugins, classify,
    };
    const TS: &str = "export interface Shape {\n  area(): number;\n}\nexport class Circle implements Shape {\n  radius(): number { return this.find(); }\n}\nexport function find(): number { return 1; }\nexport const area = (x: number) => x * x;\n// class Ghost {}\n";
    const JAVA: &str = "package com.demo;\n\npublic class Foo extends Base implements Shape {\n  public void bar() {\n    baz();\n  }\n  public void baz() { }\n}\n";
    const TONEL: &str =
        "Class {\n  #category : 'Tools-Demo'\n}\n\nDemo >> bar\n  ^ 1\n\nmethod: baz\n  ^ 2\n";
    const TS_KEYS: &str =
        "src/shapes.ts#Shape,src/shapes.ts#Circle,src/shapes.ts#find,src/shapes.ts#area";
    const JAVA_KEYS: &str =
        "package:com.demo,src/Foo.java#Foo,src/Foo.java#Foo#bar,src/Foo.java#Foo#baz";
    const PHARO_KEYS: &str = "Tools-Demo/Demo#bar,Tools-Demo/Demo#baz";
    const RUST: &str = "use std::fmt::Debug;\n// struct Ghost {}\npub struct Point { x: i32 }\npub trait Draw { fn draw(&self); }\npub enum Shape { Circle }\npub union Bits { a: u32 }\npub mod geo {\n  pub struct Line { a: Point }\n  impl Draw for Line {\n    pub fn draw(&self) {\n      helper();\n    }\n  }\n  pub mod inner {\n    pub fn ping() {}\n  }\n}\nimpl Point {\n  pub fn new() -> Self { Self { x: 0 } }\n  pub async fn load(&self) {}\n}\npub fn helper() { let s = \"fn fake()\"; }\nfoo! { struct MacroGhost {} }\n";
    const RUST_KEYS: &str = "src/lib.rs#Point,src/lib.rs#Draw,src/lib.rs#Shape,src/lib.rs#Bits,src/lib.rs#geo,src/lib.rs#geo#Line,src/lib.rs#geo#Line#draw,src/lib.rs#geo#inner,src/lib.rs#geo#inner#ping,src/lib.rs#Point#new,src/lib.rs#Point#load,src/lib.rs#helper";
    fn keys(plugin: &dyn LanguagePlugin, path: &str, src: &str) -> Vec<String> {
        let entities = plugin.symbols(path, src).expect("symbols");
        entities.into_iter().map(|item| item.key).collect()
    }

    fn edges(plugin: &dyn LanguagePlugin, path: &str, src: &str) -> Vec<CodeRelation> {
        plugin.relations(path, src).expect("relations")
    }

    fn has(es: &[CodeRelation], f: &str, t: &str, k: RelationKind) -> bool {
        es.iter()
            .any(|e| e.from.ends_with(f) && e.to.ends_with(t) && e.kind == k)
    }
    #[test]
    fn classify_maps_extensions() {
        for entry in "ts:typescript tsx:typescript js:javascript jsx:javascript java:java rs:rust st:pharo tonel:pharo".split(' ') {
            let (ext, language) = entry.split_once(':').expect("pair");
            assert_eq!(classify(&format!("src/a.{ext}")), (!language.is_empty()).then_some(language));
        }
        assert_eq!(classify(".ts"), None);
    }

    #[test]
    fn typescript_and_javascript() {
        let ts_keys = keys(&TypeScriptProvider, "src/shapes.ts", TS);
        assert_eq!(ts_keys.join(","), TS_KEYS);
        assert_eq!(ts_keys, keys(&TypeScriptProvider, "src/shapes.ts", TS));
        let te = edges(&TypeScriptProvider, "src/shapes.ts", TS);
        assert!(has(&te, "#Circle", "#Shape", RelationKind::Implements));
        assert!(has(&te, "#Circle", "#find", RelationKind::Calls));
        let js_keys = keys(&JavaScriptProvider, "src/shapes.js", TS);
        assert!(!js_keys.iter().any(|key| key.ends_with("#Shape")));
        let je = edges(&JavaScriptProvider, "src/shapes.js", TS);
        assert!(je.iter().any(|e| e.kind == RelationKind::Calls));
    }

    #[test]
    fn java_uses_nested_keys_and_edges() {
        let keys = keys(&JavaProvider, "src/Foo.java", JAVA);
        assert_eq!(keys.join(","), JAVA_KEYS);
        let edges = edges(&JavaProvider, "src/Foo.java", JAVA);
        assert!(has(&edges, "#Foo", "#Base", RelationKind::Extends));
        assert!(has(&edges, "#Foo", "#Shape", RelationKind::Implements));
        assert!(has(&edges, "#bar", "#baz", RelationKind::Calls));
    }

    #[test]
    fn rust_declarations_and_impl_relations() {
        let provider = RustProvider;
        assert_eq!(provider.manifest().id, "rust-static");
        assert_eq!(provider.manifest().languages, ["rust"]);
        let entities = provider.symbols("src/lib.rs", RUST).expect("rust symbols");
        assert_eq!(
            entities
                .iter()
                .map(|item| item.key.as_str())
                .collect::<Vec<_>>()
                .join(","),
            RUST_KEYS
        );
        let parents = entities
            .iter()
            .map(|item| item.parent_key.as_deref().unwrap_or("-"))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            parents,
            "-,-,-,-,-,src/lib.rs#geo,src/lib.rs#geo#Line,src/lib.rs#geo,src/lib.rs#geo#inner,src/lib.rs#Point,src/lib.rs#Point,-"
        );
        assert!(
            entities
                .iter()
                .all(|item| item.language.as_deref() == Some("rust"))
        );
        assert!(!entities.iter().any(|item| item.name.contains("Ghost")));
        let relations = provider
            .relations("src/lib.rs", RUST)
            .expect("rust relations");
        assert!(has(&relations, "#Line", "#Draw", RelationKind::Implements));
        assert!(has(&relations, "#draw", "#helper", RelationKind::Calls));
        assert_eq!(
            keys(&provider, "src/lib.rs", RUST),
            keys(&provider, "src/lib.rs", RUST)
        );
        assert_eq!(
            provider.relations("src/lib.rs", RUST).expect("again"),
            relations
        );
    }

    #[test]
    fn pharo_tonel_and_builtin_registry() {
        let provider = PharoStaticProvider;
        assert!(!provider.manifest().capabilities.writes);
        let pharo_keys = keys(&provider, "src/Demo.class.st", TONEL);
        assert_eq!(pharo_keys.join(","), PHARO_KEYS);
        assert!(edges(&provider, "src/Demo.class.st", TONEL).is_empty());
        let fb = keys(&provider, "plain/Foo.st", "method run\n  ^ 1\n");
        assert_eq!(fb.join(","), "plain/Foo#run");
        let plugins = builtin_language_plugins();
        assert_eq!(plugins.len(), 5);
        for plugin in plugins {
            assert!(keys(plugin.as_ref(), "src/x", "").is_empty());
            assert!(keys(plugin.as_ref(), "src/x", "???\nnot code\n").is_empty());
            assert!(edges(plugin.as_ref(), "src/x", "???\nnot code\n").is_empty());
            assert_eq!(plugin.manifest().mode, ProviderMode::Static);
        }
    }
}
