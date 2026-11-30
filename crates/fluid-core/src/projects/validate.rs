use std::collections::BTreeSet;

use super::{
    error::ProjectError,
    kind::ProjectKind,
    model::{Project, ProjectIndex, ProjectManifest, ProjectTrust, Repo},
};

fn text<'a>(value: &'a str, field: &'static str) -> Result<&'a str, ProjectError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ProjectError::Blank(field));
    }
    Ok(trimmed)
}

fn is_id(value: &str, max: usize) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= max
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b':' | b'-'))
}

/// Validate a project id (URL-safe, non-blank).
pub fn validate_id(value: &str) -> Result<(), ProjectError> {
    if is_id(value.trim(), 128) {
        Ok(())
    } else {
        Err(ProjectError::InvalidId("id"))
    }
}

/// Validate a repo key: lowercase, stable and usable as a path/URL segment.
pub fn validate_repo_key(value: &str) -> Result<(), ProjectError> {
    let key = value.trim();
    let bytes = key.as_bytes();
    let valid = !bytes.is_empty()
        && bytes.len() <= 64
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        });
    if valid {
        Ok(())
    } else {
        Err(ProjectError::InvalidRepoKey(value.to_string()))
    }
}

/// Derive a stable repo key from a relative checkout path.
pub fn repo_key_from_path(path: &str) -> String {
    let mut key = path
        .trim()
        .trim_matches(|part| part == '/' || part == '\\')
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>();
    while key.contains("--") {
        key = key.replace("--", "-");
    }
    let key = key.trim_matches('-').to_string();
    if key.is_empty() {
        "repo".to_string()
    } else {
        key
    }
}

/// Validate a repository URL: `https://host/owner/repo[.git]`, `ssh://…`, `git://…` or the scp-like
/// `git@host:owner/repo[.git]` form. Pure and lexical: no DNS, network or filesystem access.
pub fn validate_remote_repo_url(value: &str) -> Result<(), ProjectError> {
    let remote = value.trim();
    let invalid = || ProjectError::InvalidRemoteUrl(value.to_string());
    if remote.is_empty() || remote.len() > 512 || remote.chars().any(char::is_whitespace) {
        return Err(invalid());
    }
    let path = if let Some(rest) = remote.strip_prefix("git@") {
        let (host, path) = rest.split_once(':').ok_or_else(invalid)?;
        if !is_host(host) {
            return Err(invalid());
        }
        path
    } else {
        let (scheme, rest) = remote.split_once("://").ok_or_else(invalid)?;
        if !matches!(
            scheme.to_ascii_lowercase().as_str(),
            "http" | "https" | "ssh" | "git"
        ) {
            return Err(invalid());
        }
        let (authority, path) = rest.split_once('/').ok_or_else(invalid)?;
        if !is_host(authority.rsplit('@').next().unwrap_or(authority)) {
            return Err(invalid());
        }
        path
    };
    let segments = path
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .split('/')
        .collect::<Vec<_>>();
    if path.contains(['?', '#'])
        || segments.len() < 2
        || segments
            .iter()
            .any(|part| part.is_empty() || *part == "." || *part == ".." || part.contains('@'))
    {
        return Err(invalid());
    }
    Ok(())
}

fn is_host(host: &str) -> bool {
    let host = host.split_once(':').map_or(host, |(name, _)| name);
    !host.is_empty() && host.len() <= 255 && !host.contains('/') && !host.contains('@')
}

/// Prefix a provider-local entity key with its repo: `<repoKey>::<localKey>`.
pub fn namespaced_key(repo_key: &str, local_key: &str) -> Result<String, ProjectError> {
    validate_repo_key(repo_key)?;
    let local = text(local_key, "localKey")?;
    if local.contains("::") {
        return Err(ProjectError::InvalidKey(local_key.to_string()));
    }
    Ok(format!("{repo_key}::{local}"))
}

/// Split a namespaced entity key back into its repo and provider-local parts.
pub fn split_namespaced_key(key: &str) -> Option<(String, String)> {
    let (repo_key, local_key) = key.split_once("::")?;
    if validate_repo_key(repo_key).is_err() || local_key.trim().is_empty() {
        return None;
    }
    Some((repo_key.to_string(), local_key.to_string()))
}

impl Repo {
    pub fn validate(&self) -> Result<(), ProjectError> {
        self.validate_for(ProjectKind::Local)
    }

    /// Validate a repo under a project kind. Local repos keep a required relative path; pharo repos
    /// omit it and declare a remote URL instead.
    pub fn validate_for(&self, kind: ProjectKind) -> Result<(), ProjectError> {
        validate_repo_key(&self.key)?;
        match (&self.path, kind) {
            (Some(path), _) => {
                super::path::validate_relative_path(path, true, "repo.path")?;
            }
            (None, ProjectKind::Local) => {
                return Err(ProjectError::MissingRepoPath(self.key.clone()));
            }
            (None, ProjectKind::Pharo) => {}
        }
        match (&self.remote_url, kind) {
            (Some(remote), _) => {
                validate_remote_repo_url(remote)?;
            }
            (None, ProjectKind::Pharo) => {
                return Err(ProjectError::MissingRemoteUrl(self.key.clone()));
            }
            (None, ProjectKind::Local) => {}
        }
        if let Some(branch) = &self.default_branch {
            text(branch, "repo.defaultBranch")?;
        }
        Ok(())
    }
}

impl ProjectManifest {
    pub fn validate(&self) -> Result<(), ProjectError> {
        validate_id(&self.id)?;
        text(&self.name, "name")?;
        if self.repos.is_empty() {
            return Err(ProjectError::Blank("repos"));
        }
        if let Some(config) = &self.pharo_config {
            if config.command.is_empty()
                || config.command.iter().any(|part| part.trim().is_empty())
                || config.project.trim().is_empty()
            {
                return Err(ProjectError::InvalidPharoConfig);
            }
        }
        let mut keys = BTreeSet::new();
        let mut paths = BTreeSet::new();
        for repo in &self.repos {
            repo.validate_for(self.kind)?;
            if !keys.insert(repo.key.clone()) {
                return Err(ProjectError::DuplicateRepoKey(repo.key.clone()));
            }
            if let Some(path) = &repo.path
                && !paths.insert(path.clone())
            {
                return Err(ProjectError::DuplicateRepoPath(path.clone()));
            }
        }
        for relation in &self.relations {
            if !keys.contains(&relation.from_repo) || !keys.contains(&relation.to_repo) {
                return Err(ProjectError::InvalidRelation(format!(
                    "{} -> {}",
                    relation.from_repo, relation.to_repo
                )));
            }
            text(&relation.target, "relation.target")?;
            text(&relation.evidence, "relation.evidence")?;
        }
        Ok(())
    }

    /// Bind the manifest to a checkout and pick the default active repository.
    pub fn into_project(
        self,
        workspace_root: impl Into<String>,
        active_repo: Option<&str>,
    ) -> Result<Project, ProjectError> {
        self.validate()?;
        let root = workspace_root.into();
        text(&root, "workspaceRoot")?;
        let active = match active_repo {
            Some(key) => {
                validate_repo_key(key)?;
                if !self.repos.iter().any(|repo| repo.key == key) {
                    return Err(ProjectError::UnknownRepo(key.to_string()));
                }
                key.to_string()
            }
            None => self.repos[0].key.clone(),
        };
        Ok(Project {
            version: self.version,
            id: self.id,
            name: self.name,
            kind: self.kind,
            pharo_config: self.pharo_config,
            workspace_root: root,
            repos: self.repos,
            active_repo: active,
            settings: self.settings,
            relations: self.relations,
        })
    }
}

impl Project {
    pub fn repo(&self, key: &str) -> Option<&Repo> {
        self.repos.iter().find(|repo| repo.key == key)
    }

    pub fn validate(&self) -> Result<(), ProjectError> {
        validate_id(&self.id)?;
        text(&self.name, "name")?;
        text(&self.workspace_root, "workspaceRoot")?;
        if self.repos.is_empty() {
            return Err(ProjectError::Blank("repos"));
        }
        let manifest = ProjectManifest {
            version: self.version,
            id: self.id.clone(),
            name: self.name.clone(),
            kind: self.kind,
            pharo_config: self.pharo_config.clone(),
            repos: self.repos.clone(),
            settings: self.settings.clone(),
            relations: self.relations.clone(),
        };
        manifest.validate()?;
        if self.repo(&self.active_repo).is_none() {
            return Err(ProjectError::UnknownRepo(self.active_repo.clone()));
        }
        Ok(())
    }

    /// Resolve a path against a member repo of this project. Pure and lexical.
    pub fn scope_path(
        &self,
        repo_key: &str,
        relative_path: &str,
    ) -> Result<super::path::ScopedPath, ProjectError> {
        let repo = self
            .repo(repo_key)
            .ok_or_else(|| ProjectError::UnknownRepo(repo_key.to_string()))?;
        super::path::scope_path(&self.workspace_root, &self.repos, &repo.key, relative_path)
    }

    pub fn trust_for(&self, repo_key: &str) -> ProjectTrust {
        self.repo(repo_key)
            .and_then(|repo| repo.trust)
            .unwrap_or(self.settings.default_trust)
    }
}

impl ProjectIndex {
    pub fn validate(&self) -> Result<(), ProjectError> {
        let mut ids = BTreeSet::new();
        for entry in &self.projects {
            validate_id(&entry.id)?;
            text(&entry.name, "projectRef.name")?;
            text(&entry.root, "projectRef.root")?;
            if let Some(key) = &entry.active_repo {
                validate_repo_key(key)?;
            }
            if !ids.insert(entry.id.clone()) {
                return Err(ProjectError::InvalidId("duplicate project id"));
            }
        }
        if let Some(active) = &self.active_id {
            validate_id(active)?;
            if !ids.contains(active) {
                return Err(ProjectError::UnknownRepo(active.clone()));
            }
        }
        Ok(())
    }
}
