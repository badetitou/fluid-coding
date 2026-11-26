//! Conservative Rust provider and its line-level helpers.

use super::rust_scan::scan_rust;
use super::{Relations, Symbols, graph_manifest};
use crate::plugins::PluginError;
use crate::plugins::language::{LanguagePlugin, entity, ident};
use crate::{CodeEntity, EntityKind, LanguageProvider};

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
pub(super) struct RustScope {
    pub(super) key: String,
    pub(super) owner: String,
    pub(super) depth: u32,
    pub(super) is_impl: bool,
}

pub(super) fn rust_word<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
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

pub(super) fn rust_after<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = rust_word(line, keyword)?;
    rest.starts_with(char::is_whitespace)
        .then(|| rest.trim_start())
}

pub(super) fn rust_impl(line: &str) -> Option<(&str, Option<&str>)> {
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
pub(super) fn rust_mask(line: &str, block: &mut bool) -> String {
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

pub(super) fn rust_key(path: &str, modules: &[String], name: &str) -> String {
    if modules.is_empty() {
        format!("{path}#{name}")
    } else {
        format!("{path}#{}#{name}", modules.join("#"))
    }
}

pub(super) struct RustDecl<'a> {
    pub(super) name: &'a str,
    pub(super) kind: EntityKind,
    pub(super) key: String,
    pub(super) parent: Option<String>,
    pub(super) line: usize,
    pub(super) end_column: u32,
}

pub(super) fn push_rust(entities: &mut Vec<CodeEntity>, path: &str, decl: RustDecl<'_>) -> String {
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

pub(super) fn rust_is_use(text: &str) -> bool {
    let line = text.trim_start();
    line.starts_with("use ") || line.starts_with("pub use ") || line.starts_with("extern ")
}
