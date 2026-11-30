//! Explicit Apply: validate everything, then write the manifest, index and active selection.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use fluid_core::{
    PluginManifest, Project, ProjectError, ProjectSettings, ProjectTrust, Repo, SetupApplyRequest,
    SetupApplyResult, SetupError, SetupTaskProvider, TrustMode, missing_permissions,
    validate_declared_permissions, validate_proposal, validate_root_text,
};

use crate::ProjectRegistry;

use super::{SetupContext, resolve_root};

/// Validate first; every write happens only after permission gating and tool preflight succeed.
pub(crate) fn apply(
    registry: &mut ProjectRegistry,
    setup: &SetupContext,
    request: SetupApplyRequest,
    manifests: &[PluginManifest],
) -> Result<SetupApplyResult, SetupError> {
    let proposal = &request.proposal;
    let known_ids = manifests
        .iter()
        .map(|manifest| manifest.id.clone())
        .collect::<Vec<_>>();
    validate_proposal(proposal, &known_ids)?;
    validate_declared_permissions(proposal, manifests)?;
    let required = missing_permissions(proposal, manifests);
    let denied = required
        .into_iter()
        .filter(|permission| !request.allow_permissions.contains(permission))
        .collect::<Vec<_>>();
    if !denied.is_empty() {
        return Err(SetupError::PermissionDenied(denied));
    }
    if proposal.kind.is_pharo() {
        if let Some(tool) = setup.missing_pharo_tool() {
            return Err(SetupError::MissingTool(tool));
        }
    }

    let id = unique_id(&proposal.project.name, registry)?;
    let (root, created_root) = if proposal.kind.is_pharo() {
        let root = metadata_root(setup, &proposal.project.root)?;
        let created = !root.exists();
        fs::create_dir_all(&root).map_err(io)?;
        let rollback = created.then_some(root.clone());
        (root, rollback)
    } else {
        let root = resolve_root(&proposal.project.root)?;
        let canonical_root = fs::canonicalize(&root).map_err(io)?;
        validate_repos(&canonical_root, proposal)?;
        (canonical_root, None)
    };
    let trust = project_trust(proposal.trust);
    let repos = proposal
        .repos
        .iter()
        .map(|repo| Repo {
            key: repo.repo_key.clone(),
            path: repo.path.clone(),
            remote_url: repo.remote_url.clone(),
            default_branch: None,
            languages: repo.languages.clone(),
            trust: Some(trust),
            trusted: true,
        })
        .collect();
    let settings = ProjectSettings {
        default_trust: trust,
        plugins: proposal
            .plugins
            .iter()
            .filter(|choice| choice.enabled)
            .map(|choice| choice.id.clone())
            .collect(),
        tags: Vec::new(),
        task_providers: vec![provider_name(proposal.task_provider).to_string()],
    };
    let create = crate::CreateProjectRequest {
        id: id.clone(),
        name: proposal.project.name.trim().to_string(),
        root: root.to_string_lossy().to_string(),
        kind: proposal.kind,
        pharo_config: proposal.pharo_config.clone(),
        repos,
        settings,
        relations: Vec::new(),
        active_repo: None,
    };

    // A failed index write must not leave a different active project behind.
    let backup = fs::read(setup.index_path()).ok();
    if let Err(error) = registry.upsert(create) {
        restore(setup.index_path(), backup);
        if let Some(root) = created_root {
            let _ = fs::remove_dir_all(root);
        }
        return Err(SetupError::Io(error.to_string()));
    }
    Ok(SetupApplyResult {
        project_id: id,
        active: true,
        launch_path: "/".to_string(),
    })
}

/// A pharo root is metadata only: it must stay under the fluid home and may not exist yet.
fn metadata_root(setup: &SetupContext, text: &str) -> Result<PathBuf, SetupError> {
    validate_root_text(text)?;
    let value = text.trim();
    let home =
        fs::canonicalize(setup.home_path()).unwrap_or_else(|_| setup.home_path().to_path_buf());
    let expanded = if value == "~" {
        home.clone()
    } else if let Some(rest) = value.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(value)
    };
    let absolute = if expanded.is_absolute() {
        expanded
    } else {
        std::env::current_dir().map_err(io)?.join(expanded)
    };
    if !absolute.starts_with(&home) {
        return Err(SetupError::InvalidPath {
            field: "root",
            value: text.to_string(),
        });
    }
    Ok(absolute)
}

/// Pure helper used by the context probe and its unit test.
pub(crate) fn missing_pharo_tool_with(available: impl Fn(&str) -> bool) -> Option<&'static str> {
    if !available("node") {
        Some("node")
    } else if !available("npx") {
        Some("npx")
    } else {
        None
    }
}

fn validate_repos(root: &Path, proposal: &fluid_core::SetupProposal) -> Result<(), SetupError> {
    for repo in &proposal.repos {
        let declared = repo.path.as_deref().ok_or_else(|| {
            SetupError::Project(ProjectError::MissingRepoPath(repo.repo_key.clone()))
        })?;
        let path = root.join(declared);
        if !path.is_dir() {
            return Err(SetupError::InvalidPath {
                field: "repo.path",
                value: declared.to_string(),
            });
        }
        let canonical = fs::canonicalize(&path).map_err(io)?;
        if !canonical.starts_with(root) {
            return Err(SetupError::InvalidPath {
                field: "repo.path",
                value: declared.to_string(),
            });
        }
    }
    Ok(())
}

fn unique_id(name: &str, registry: &ProjectRegistry) -> Result<String, SetupError> {
    let mut slug = name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-').to_string();
    let base = if slug.is_empty() {
        "project".to_string()
    } else {
        slug.chars().take(64).collect::<String>()
    };
    fluid_core::validate_id(&base).map_err(SetupError::Project)?;
    let existing = registry
        .list()
        .into_iter()
        .map(|project: Project| project.id)
        .collect::<BTreeSet<_>>();
    if !existing.contains(&base) {
        return Ok(base);
    }
    for suffix in 2..1_000 {
        let candidate = format!("{base}-{suffix}");
        if !existing.contains(&candidate) {
            return Ok(candidate);
        }
    }
    Err(SetupError::Io(
        "could not allocate a unique project id".into(),
    ))
}

fn restore(path: &Path, backup: Option<Vec<u8>>) {
    match backup {
        Some(bytes) => {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, bytes);
        }
        None => {
            let _ = fs::remove_file(path);
        }
    }
}

fn project_trust(trust: TrustMode) -> ProjectTrust {
    match trust {
        TrustMode::Propose => ProjectTrust::Propose,
        TrustMode::Edit => ProjectTrust::Edit,
        TrustMode::Auto => ProjectTrust::Auto,
    }
}

fn provider_name(provider: SetupTaskProvider) -> &'static str {
    match provider {
        SetupTaskProvider::Local => "local",
        SetupTaskProvider::Github => "github",
        SetupTaskProvider::Gitlab => "gitlab",
    }
}

fn io(error: std::io::Error) -> SetupError {
    SetupError::Io(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pharo_preflight_names_the_missing_tool() {
        assert_eq!(missing_pharo_tool_with(|_| true), None);
        assert_eq!(
            missing_pharo_tool_with(|program| program == "npx"),
            Some("node")
        );
        assert_eq!(
            missing_pharo_tool_with(|program| program == "node"),
            Some("npx")
        );
    }
}
