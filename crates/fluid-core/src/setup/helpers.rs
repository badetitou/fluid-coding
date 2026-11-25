//! Pure parsing, validation and merge helpers. No filesystem, process or clock access.

use std::collections::BTreeSet;

use crate::{PluginManifest, validate_id, validate_relative_path, validate_repo_key};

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

/// Language names come from observed file names, never from the LLM.
pub fn languages_from_files(files: &[String]) -> Vec<String> {
    let patterns: [(&str, &str); 11] = [
        (".ts", "typescript"),
        (".tsx", "typescript"),
        ("tsconfig.json", "typescript"),
        (".js", "javascript"),
        (".jsx", "javascript"),
        (".java", "java"),
        ("pom.xml", "java"),
        (".tonel", "pharo"),
        (".py", "python"),
        ("go.mod", "go"),
        ("package.json", "javascript"),
    ];
    let mut found = BTreeSet::new();
    for file in files {
        for (suffix, language) in patterns {
            if file.ends_with(suffix) {
                found.insert(language.to_string());
            }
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
