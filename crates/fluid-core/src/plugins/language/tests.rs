use super::*;
use crate::plugins::language_providers::{
    JavaProvider, JavaScriptProvider, PharoStaticProvider, RustProvider, TypeScriptProvider,
    builtin_language_plugins, classify,
};
use crate::{CodeRelation, ProviderMode, RelationKind};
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
