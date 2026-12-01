use std::{
    fs, io,
    path::{Path, PathBuf},
};

use fluid_core::{PROJECT_CONFIG_PATH, Project, ProjectError, ProjectManifest, Repo};

use super::RegistryError;

pub(crate) fn fallback_project(workspace: &Path) -> Result<Project, RegistryError> {
    let manifest = ProjectManifest {
        version: 1,
        id: "default".into(),
        name: "Default project".into(),
        kind: fluid_core::ProjectKind::Local,
        pharo_config: None,
        repos: vec![Repo {
            key: "main".into(),
            path: Some(".".into()),
            remote_url: None,
            default_branch: None,
            languages: Vec::new(),
            trust: None,
            trusted: true,
        }],
        settings: fluid_core::ProjectSettings::default(),
        relations: Vec::new(),
    };
    Ok(manifest.into_project(workspace.to_string_lossy().to_string(), None)?)
}

pub(crate) fn absolute_root(root: &str) -> Result<PathBuf, RegistryError> {
    let value = root.trim();
    if value.is_empty() {
        return Err(ProjectError::Blank("root").into());
    }
    let path = PathBuf::from(value);
    if path.is_absolute() {
        Ok(path)
    } else {
        let current =
            std::env::current_dir().map_err(|error| RegistryError::Io(error.to_string()))?;
        Ok(current.join(path))
    }
}

pub(crate) fn read_json<T: serde::de::DeserializeOwned>(
    path: &Path,
) -> Result<Option<T>, RegistryError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(serde_json::from_str(&text)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(RegistryError::Io(format!("{}: {error}", path.display()))),
    }
}

pub(crate) fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), RegistryError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| RegistryError::Io(error.to_string()))?;
    }
    let text = serde_json::to_string_pretty(value)?;
    fs::write(path, text).map_err(|error| RegistryError::Io(format!("{}: {error}", path.display())))
}

pub(crate) fn read_project(
    root: &Path,
    active_repo: Option<&str>,
) -> Result<Option<Project>, RegistryError> {
    let path = root.join(PROJECT_CONFIG_PATH);
    let Some(mut raw) = read_json::<serde_json::Value>(&path)? else {
        return Ok(None);
    };
    super::trust_repair::ignore_invalid_trust(&mut raw, &path);
    let manifest: ProjectManifest = serde_json::from_value(raw)?;
    let root_string = root.to_string_lossy().to_string();
    match manifest
        .clone()
        .into_project(root_string.clone(), active_repo)
    {
        Ok(project) => Ok(Some(project)),
        // A stale index selection must not prevent the project from loading.
        Err(ProjectError::UnknownRepo(_)) => Ok(Some(manifest.into_project(root_string, None)?)),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn write_project(project: &Project) -> Result<(), RegistryError> {
    let manifest = ProjectManifest {
        version: project.version,
        id: project.id.clone(),
        name: project.name.clone(),
        kind: project.kind,
        pharo_config: project.pharo_config.clone(),
        repos: project.repos.clone(),
        settings: project.settings.clone(),
        relations: project.relations.clone(),
    };
    let path = Path::new(&project.workspace_root).join(PROJECT_CONFIG_PATH);
    write_json(&path, &manifest)
}
