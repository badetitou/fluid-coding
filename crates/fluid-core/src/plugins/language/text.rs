// Conservative helpers for the static providers in `language_providers`: text scanning only, no
// regex engine, parser, filesystem, process or panics on arbitrary input.

use crate::{
    CodeEntity, CodeRelation, EntityKind, LanguageProvider, ProviderCapabilities, ProviderMode,
    RelationKind, SourceRange,
};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::plugins) fn graph_capabilities() -> ProviderCapabilities {
    ProviderCapabilities {
        symbols: true,
        relations: true,
        impact: true,
        eval: true,
        ..ProviderCapabilities::default()
    }
}

pub(in crate::plugins) fn static_manifest(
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

pub(in crate::plugins) fn entity(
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

pub(in crate::plugins) fn code_line(raw: &str) -> &str {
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

pub(in crate::plugins) fn after_keyword<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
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

pub(in crate::plugins) fn ident(text: &str) -> Option<&str> {
    let text = text.trim().trim_start_matches(['\'', '"']);
    let end = text
        .find(|character: char| !is_ident_char(character))
        .unwrap_or(text.len());
    let name = &text[..end];
    (!name.is_empty() && !name.as_bytes()[0].is_ascii_digit()).then_some(name)
}

pub(in crate::plugins) fn implements_list(text: &str) -> Vec<&str> {
    after_keyword(text, "implements")
        .map(|rest| rest.split(',').filter_map(ident).collect())
        .unwrap_or_default()
}

/// Deterministic edge set: `RelationKind` has no `Ord`, so the key includes its debug name.
pub(in crate::plugins) type EdgeMap = BTreeMap<String, CodeRelation>;

pub(in crate::plugins) fn insert_edge(
    edges: &mut EdgeMap,
    from: String,
    to: String,
    kind: RelationKind,
) {
    let relation = CodeRelation::new(from, to, kind);
    let id = format!("{}|{}|{:?}", relation.from, relation.to, relation.kind);
    edges.insert(id, relation);
}

pub(in crate::plugins) fn edge_values(edges: EdgeMap) -> Vec<CodeRelation> {
    edges.into_values().collect()
}

pub(in crate::plugins) fn call_edges(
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

pub(in crate::plugins) fn java_method<'a>(text: &'a str, class: &str) -> Option<&'a str> {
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

pub(in crate::plugins) fn quoted_after(text: &str, marker: &str) -> Option<String> {
    let rest = text.split_once(marker)?.1;
    let start = rest.find('\'')? + 1;
    let end = rest[start..].find('\'')? + start;
    Some(rest[start..end].trim().to_owned())
}

pub(in crate::plugins) fn tonel_package(path: &str, source: &str) -> String {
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

pub(in crate::plugins) fn tonel_class(path: &str) -> String {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    file.strip_suffix(".class.st")
        .or_else(|| file.strip_suffix(".tonel"))
        .or_else(|| file.strip_suffix(".st"))
        .unwrap_or(file)
        .to_owned()
}

pub(in crate::plugins) fn tonel_selector(text: &str) -> Option<&str> {
    let text = text.trim();
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'))
        .unwrap_or(text.len());
    let selector = &text[..end];
    (!selector.is_empty() && !selector.starts_with(':')).then_some(selector)
}
