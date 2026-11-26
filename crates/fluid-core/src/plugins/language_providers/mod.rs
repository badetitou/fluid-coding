//! Built-in static language providers composed from the shared text-scanning helpers in `language`.
//! Language ids, extensions and markers are owned by `badetitou/model` (`model-detect`); fluid is
//! the shared UI/contract layer. These providers are deterministic fallbacks for offline setup:
//! full SCIP-backed semantics (Rust via `model-lang-rust`) arrive later through typed adapters,
//! never as hard parsing dependencies here.

mod ecmascript;
mod java;
mod pharo;
mod rust;
mod rust_scan;

use super::{
    LanguagePlugin,
    language::{graph_capabilities, static_manifest},
};
use crate::{CodeEntity, CodeRelation, LanguageProvider, ProviderCapabilities};

pub use ecmascript::{JavaScriptProvider, TypeScriptProvider};
pub use java::JavaProvider;
pub use pharo::PharoStaticProvider;
pub use rust::RustProvider;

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
