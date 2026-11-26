//! Compose provider-local symbols into one project-level `CodeGraph` with namespaced keys.
//! All parsing stays in `fluid-core`'s built-in providers; this module only normalizes keys.

use std::collections::BTreeMap;

use fluid_core::{
    CodeEntity, CodeGraph, CodeRelation, LanguagePlugin, LanguageProvider, Project, Repo, classify,
    classify_role, namespaced_key,
};

use crate::{error::IndexError, files::SourceFile};

/// Build the graph from real files. Unknown file types are left for live adapters, not invented.
pub(crate) fn build(
    project: &Project,
    files: &[SourceFile],
    plugins: &[Box<dyn LanguagePlugin>],
    warnings: &mut Vec<String>,
) -> CodeGraph {
    let mut entities: BTreeMap<String, CodeEntity> = BTreeMap::new();
    let mut relations: BTreeMap<String, CodeRelation> = BTreeMap::new();

    for file in files {
        let Some(repo) = project.repo(&file.repo_key) else {
            warnings.push(format!(
                "file `{}` belongs to unknown repo `{}`; skipped",
                file.relative_path, file.repo_key
            ));
            continue;
        };
        let Some(language) = classify(&file.provider_path) else {
            continue;
        };
        let Some(plugin) = plugins.iter().find(|plugin| {
            let manifest = plugin.manifest();
            settings_allow(project, &manifest)
                && repo_allows(repo, language, &manifest)
                && manifest
                    .languages
                    .iter()
                    .any(|declared| declared.as_str() == language)
        }) else {
            continue;
        };
        let symbols = match plugin.symbols(&file.provider_path, &file.source) {
            Ok(symbols) => symbols,
            Err(error) => {
                warnings.push(format!(
                    "provider `{}` failed on `{}`: {error}",
                    plugin.manifest().id,
                    file.provider_path
                ));
                continue;
            }
        };
        for entity in symbols {
            if let Some(entity) =
                normalize_entity(entity, &file.repo_key, &file.provider_path, warnings)
            {
                entities.entry(entity.key.clone()).or_insert(entity);
            }
        }
        let edges = match plugin.relations(&file.provider_path, &file.source) {
            Ok(edges) => edges,
            Err(error) => {
                warnings.push(format!(
                    "provider `{}` failed on relations for `{}`: {error}",
                    plugin.manifest().id,
                    file.provider_path
                ));
                continue;
            }
        };
        for relation in edges {
            if let Some(relation) =
                normalize_relation(relation, &file.repo_key, &file.provider_path, warnings)
            {
                let id = format!("{}|{}|{:?}", relation.from, relation.to, relation.kind);
                relations.entry(id).or_insert(relation);
            }
        }
    }

    CodeGraph::new(
        entities.into_values().collect(),
        relations.into_values().collect(),
    )
}

fn normalize_entity(
    mut entity: CodeEntity,
    repo_key: &str,
    provider_path: &str,
    warnings: &mut Vec<String>,
) -> Option<CodeEntity> {
    entity.key = match namespaced(repo_key, provider_path, &entity.key) {
        Ok(key) => key,
        Err(error) => {
            warnings.push(format!(
                "skipped entity `{}` in repo `{repo_key}`: {error}",
                entity.name
            ));
            return None;
        }
    };
    entity.parent_key = match entity.parent_key.take() {
        Some(parent) => match namespaced(repo_key, provider_path, &parent) {
            Ok(key) => Some(key),
            Err(error) => {
                warnings.push(format!(
                    "dropped parent of `{}` in repo `{repo_key}`: {error}",
                    entity.name
                ));
                None
            }
        },
        None => None,
    };
    entity.role = classify_role(provider_path);
    Some(entity)
}

fn normalize_relation(
    mut relation: CodeRelation,
    repo_key: &str,
    provider_path: &str,
    warnings: &mut Vec<String>,
) -> Option<CodeRelation> {
    let from = match namespaced(repo_key, provider_path, &relation.from) {
        Ok(key) => key,
        Err(error) => {
            warnings.push(format!(
                "skipped relation from `{}` in repo `{repo_key}`: {error}",
                relation.from
            ));
            return None;
        }
    };
    let to = match namespaced(repo_key, provider_path, &relation.to) {
        Ok(key) => key,
        Err(error) => {
            warnings.push(format!(
                "skipped relation to `{}` in repo `{repo_key}`: {error}",
                relation.to
            ));
            return None;
        }
    };
    relation.from = from;
    relation.to = to;
    Some(relation)
}

/// Provider keys embed the repo-prefixed path. Translate that path back to the repo-relative form
/// before adding the ADR-0014 `<repoKey>::` prefix, so keys are `web::src/App.tsx#App` and not
/// `web::web/src/App.tsx#App`. Keys without a path (Java packages, Pharo selectors) pass through.
fn namespaced(repo_key: &str, provider_path: &str, key: &str) -> Result<String, IndexError> {
    let relative = provider_path
        .strip_prefix(repo_key)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(provider_path);
    let local = match key.strip_prefix(provider_path) {
        Some(tail) => format!("{relative}{tail}"),
        None => key.to_string(),
    };
    namespaced_key(repo_key, &local).map_err(IndexError::from)
}

fn settings_allow(project: &Project, manifest: &LanguageProvider) -> bool {
    let configured = &project.settings.plugins;
    configured.is_empty()
        || configured.iter().any(|entry| {
            manifest.id.as_str() == entry.as_str()
                || manifest.languages.iter().any(|language| {
                    entry.as_str() == language.as_str()
                        || entry.as_str() == format!("{language}-static").as_str()
                        || entry.as_str() == format!("{language}-native").as_str()
                })
        })
}

fn repo_allows(repo: &Repo, language: &str, manifest: &LanguageProvider) -> bool {
    repo.languages.is_empty()
        || repo.languages.iter().any(|entry| {
            entry.as_str() == language
                || entry.as_str() == format!("{language}-static").as_str()
                || entry.as_str() == format!("{language}-native").as_str()
                || manifest
                    .languages
                    .iter()
                    .any(|declared| declared.as_str() == entry.as_str())
        })
}
