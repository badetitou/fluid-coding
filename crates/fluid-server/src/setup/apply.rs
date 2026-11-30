//! Explicit Apply: validate everything, then write the manifest, index and active selection.

use std::{collections::BTreeSet, fs, path::Path};

use fluid_core::{
    PluginManifest, Project, ProjectError, ProjectSettings, ProjectTrust, Repo, SetupApplyRequest,
    SetupApplyResult, SetupError, SetupTaskProvider, TrustMode, missing_permissions,
    validate_proposal,
};

use crate::ProjectRegistry;

use super::{SetupContext, resolve_root};

/// Validate first; every write happens only after permission gating succeeds.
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
    let required = missing_permissions(proposal, manifests);
    let denied = required
        .into_iter()
        .filter(|permission| !request.allow_permissions.contains(permission))
        .collect::<Vec<_>>();
    if !denied.is_empty() {
        return Err(SetupError::PermissionDenied(denied));
    }

    let root = resolve_root(&proposal.project.root)?;
    let canonical_root = fs::canonicalize(&root).map_err(io)?;
    if !proposal.kind.is_pharo() {
        validate_repos(&canonical_root, proposal)?;
    }
    let id = unique_id(&proposal.project.name, registry)?;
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
        return Err(SetupError::Io(error.to_string()));
    }
    Ok(SetupApplyResult {
        project_id: id,
        active: true,
        launch_path: "/".to_string(),
    })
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
