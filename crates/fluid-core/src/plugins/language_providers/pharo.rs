//! Static Pharo (Tonel) provider.

use super::{Symbols, symbols_only};
use crate::plugins::PluginError;
use crate::plugins::language::{
    LanguagePlugin, after_keyword, code_line, entity, ident, static_manifest, tonel_class,
    tonel_package, tonel_selector,
};
use crate::{CodeEntity, EntityKind, LanguageProvider};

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
