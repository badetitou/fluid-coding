//! Pure parsing, validation and merge helpers. No filesystem, process or clock access.

use std::collections::{BTreeMap, BTreeSet};

use crate::{PluginManifest, validate_id, validate_relative_path, validate_repo_key};
use model_detect::LANGUAGES;

use super::*;

/// One port for deterministic and optional LLM-enriched adapters. Proposals never write.
pub trait SetupPort {
    fn propose(
        &self,
        request: &SetupRequest,
        facts: &SetupFacts,
    ) -> Result<SetupProposal, SetupError>;
}

/// Extract only a path-looking token and an explicit project name from untrusted chat text.
pub fn parse_chat(text: &str) -> ChatHints {
    let tokens = text.split_whitespace().collect::<Vec<_>>();
    let root = tokens
        .iter()
        .find_map(|token| {
            let trimmed = token.trim_matches(|c: char| matches!(c, ',' | ';' | '.' | ':' | ')'));
            (trimmed.starts_with("~/") || trimmed.starts_with('/')).then(|| trimmed.to_string())
        })
        .unwrap_or_default();
    let name = tokens
        .iter()
        .position(|token| {
            matches!(
                token.to_ascii_lowercase().as_str(),
                "project" | "called" | "named"
            )
        })
        .and_then(|index| tokens.get(index + 1))
        .filter(|token| !token.starts_with('~') && !token.starts_with('/'))
        .map(|token| {
            token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
        })
        .filter(|token| !token.is_empty())
        .unwrap_or_default();
    ChatHints {
        name: name.to_string(),
        root,
    }
}

/// Language ids, extensions and markers come from `badetitou/model`'s `model-detect` catalogue.
/// fluid keeps only the languages it can display and analyse; it never owns a second language table.
const DETECTED_LANGUAGES: [&str; 7] = [
    "java",
    "typescript",
    "javascript",
    "python",
    "go",
    "rust",
    "pharo",
];

/// Extension -> language, with first match winning exactly as in `model-detect`.
pub fn language_extensions() -> BTreeMap<&'static str, &'static str> {
    let mut result = BTreeMap::new();
    for language in LANGUAGES {
        if DETECTED_LANGUAGES.contains(&language.id) {
            for extension in language.extensions {
                result.entry(*extension).or_insert(language.id);
            }
        }
    }
    result
}

/// Marker -> language, with the last supported spec winning. This keeps `package.json` JavaScript
/// while `tsconfig.json` stays TypeScript, matching the existing setup wire behaviour.
pub fn language_markers() -> BTreeMap<&'static str, &'static str> {
    let mut result = BTreeMap::new();
    for language in LANGUAGES {
        if DETECTED_LANGUAGES.contains(&language.id) {
            for marker in language.markers {
                result.insert(*marker, language.id);
            }
        }
    }
    result
}

fn marker_matches(marker: &str, file_name: &str) -> bool {
    match marker.strip_prefix('*') {
        Some(suffix) => file_name.ends_with(suffix),
        None => file_name == marker,
    }
}

fn language_for_file(
    file: &str,
    extensions: &BTreeMap<&'static str, &'static str>,
    markers: &BTreeMap<&'static str, &'static str>,
) -> Option<&'static str> {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    if let Some((_, extension)) = name.rsplit_once('.') {
        // `.tonel` is fluid's historical alias for model-detect's `st` extension.
        if extension == "tonel" {
            return Some("pharo");
        }
        if let Some(language) = extensions.get(extension) {
            return Some(language);
        }
    }
    markers
        .iter()
        .find(|(marker, _)| marker_matches(marker, name))
        .map(|(_, language)| *language)
}

/// Whether a scanned file name carries language metadata from `model-detect`. Adapters use this
/// instead of keeping their own marker list.
pub fn is_language_file_name(file: &str) -> bool {
    language_for_file(file, &language_extensions(), &language_markers()).is_some()
}

/// Language names come from observed file names, never from the LLM.
pub fn languages_from_files(files: &[String]) -> Vec<String> {
    let extensions = language_extensions();
    let markers = language_markers();
    let mut found = BTreeSet::new();
    for file in files {
        if let Some(language) = language_for_file(file, &extensions, &markers) {
            found.insert(language.to_string());
        }
    }
    // A TypeScript checkout also has package.json; report the more specific language only.
    if found.contains("typescript") {
        found.remove("javascript");
    }
    found.into_iter().collect()
}

/// Reject traversal and Windows-style paths before any filesystem work or write.
pub fn validate_root_text(value: &str) -> Result<(), SetupError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(SetupError::Blank("root"));
    }
    if trimmed.contains('\\') || trimmed.contains('\0') || trimmed.split('/').any(|p| p == "..") {
        return Err(SetupError::InvalidPath {
            field: "root",
            value: value.to_string(),
        });
    }
    Ok(())
}

/// Unknown plugin ids are dropped during proposal with a warning; apply is stricter.
pub fn filter_plugins(
    choices: Vec<SetupPluginChoice>,
    known_ids: &[String],
) -> (Vec<SetupPluginChoice>, Vec<String>) {
    let mut seen = BTreeSet::new();
    let mut warnings = Vec::new();
    let mut kept = Vec::new();
    for choice in choices {
        if choice.id.trim().is_empty() {
            warnings.push("A plugin choice had a blank id and was skipped.".to_string());
        } else if !known_ids.iter().any(|id| id == &choice.id) {
            warnings.push(format!(
                "Plugin `{}` is not in the registry and was skipped.",
                choice.id
            ));
        } else if seen.insert(choice.id.clone()) {
            kept.push(choice);
        } else {
            warnings.push(format!("Duplicate plugin `{}` was skipped.", choice.id));
        }
    }
    (kept, warnings)
}

/// Sensitive permissions must be explicitly allowed before any write.
pub fn missing_permissions(proposal: &SetupProposal, manifests: &[PluginManifest]) -> Vec<String> {
    let enabled = proposal
        .plugins
        .iter()
        .filter(|choice| choice.enabled)
        .map(|choice| choice.id.as_str())
        .collect::<BTreeSet<_>>();
    let sensitive = ["workspace:write", "network:out", "process:spawn"];
    let mut missing = BTreeSet::new();
    for manifest in manifests {
        if !enabled.contains(manifest.id.as_str()) {
            continue;
        }
        for permission in &manifest.permissions {
            let value = match permission {
                crate::PluginPermission::WorkspaceWrite => "workspace:write",
                crate::PluginPermission::NetworkOut => "network:out",
                crate::PluginPermission::ProcessSpawn => "process:spawn",
                _ => continue,
            };
            if sensitive.contains(&value) {
                missing.insert(value.to_string());
            }
        }
    }
    missing.into_iter().collect()
}

/// Validate every field of an untrusted (possibly edited) proposal before apply.
pub fn validate_proposal(proposal: &SetupProposal, known_ids: &[String]) -> Result<(), SetupError> {
    if proposal.project.name.trim().is_empty() {
        return Err(SetupError::Blank("project.name"));
    }
    validate_root_text(&proposal.project.root)?;
    if proposal.repos.is_empty() {
        return Err(SetupError::Blank("repos"));
    }
    let mut paths = BTreeSet::new();
    for repo in &proposal.repos {
        validate_repo_key(&repo.repo_key)?;
        validate_relative_path(&repo.path, true, "repo.path")?;
        if !paths.insert(repo.path.clone()) {
            return Err(SetupError::InvalidPath {
                field: "repo.path",
                value: repo.path.clone(),
            });
        }
    }
    for choice in &proposal.plugins {
        if choice.id.trim().is_empty() || !known_ids.iter().any(|id| id == &choice.id) {
            return Err(SetupError::UnknownPlugin(choice.id.clone()));
        }
    }
    if proposal.project.name.len() > 128 {
        return Err(SetupError::Blank("project.name"));
    }
    Ok(())
}

pub fn validate_project_id(value: &str) -> Result<(), SetupError> {
    validate_id(value).map_err(SetupError::Project)
}

/// LLM data may only change wording: the project name and plugin reasons. It never supplies a
/// path, a repo, a language or a permission.
pub fn merge_enrichment(
    mut proposal: SetupProposal,
    enrichment: Option<SetupEnrichment>,
) -> SetupProposal {
    let Some(enrichment) = enrichment else {
        return proposal;
    };
    let mut changed = false;
    if let Some(name) = enrichment.name {
        let name = name.trim().to_string();
        if !name.is_empty() && name != proposal.project.name {
            proposal.project.name = name;
            changed = true;
        }
    }
    for choice in &mut proposal.plugins {
        if let Some(reason) = enrichment.reasons.get(&choice.id) {
            let reason = reason.trim().to_string();
            if !reason.is_empty() && reason != choice.reason {
                choice.reason = reason;
                changed = true;
            }
        }
    }
    if changed {
        proposal.source = SetupSource::Mixed;
    }
    proposal
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_from_files_detects_rust_markers() {
        assert_eq!(
            languages_from_files(&["Cargo.toml".into(), "src/lib.rs".into()]),
            vec!["rust".to_string()]
        );
        assert_eq!(
            languages_from_files(&["src/main.rs".into(), "README.md".into()]),
            vec!["rust".to_string()]
        );
        assert!(!languages_from_files(&["src/main.rs".into()]).contains(&"java".to_string()));
    }

    #[test]
    fn language_metadata_comes_from_model_detect() {
        let rust = model_detect::spec("rust").expect("rust spec");
        assert!(rust.extensions.contains(&"rs"));
        assert!(rust.markers.contains(&"Cargo.toml"));
        assert!(is_language_file_name("Cargo.toml"));
        assert!(is_language_file_name("src/main.rs"));
        assert!(is_language_file_name("Core.tonel"));
        assert!(!is_language_file_name("README.md"));
    }
}
