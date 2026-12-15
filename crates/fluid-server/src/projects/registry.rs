use std::{
    collections::BTreeMap,
    fmt,
    path::{Path, PathBuf},
};

use fluid_core::{PROJECTS_INDEX_PATH, Project, ProjectError, ProjectIndex, ProjectRef, Repo};

use super::{
    CreateProjectRequest, ProjectPatch,
    files::{absolute_root, fallback_project, read_json, read_project, write_json, write_project},
};

#[derive(Debug)]
pub(crate) enum RegistryError {
    Io(String),
    Json(String),
    Validation(ProjectError),
    NotFound(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(message) => write!(formatter, "project registry I/O error: {message}"),
            Self::Json(message) => write!(formatter, "invalid project file: {message}"),
            Self::Validation(error) => write!(formatter, "{error}"),
            Self::NotFound(id) => write!(formatter, "project `{id}` not found"),
        }
    }
}

impl From<ProjectError> for RegistryError {
    fn from(error: ProjectError) -> Self {
        Self::Validation(error)
    }
}

impl From<serde_json::Error> for RegistryError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error.to_string())
    }
}

/// Local, file-backed project store. One active project per server process, as specified by ADR-0014.
#[derive(Debug, Clone)]
pub(crate) struct ProjectRegistry {
    index_path: PathBuf,
    projects: BTreeMap<String, Project>,
    active_id: String,
    /// True when at least one project came from a real manifest or the index, before the demo
    /// fallback was synthesised. Used to decide between real indexing and demo fixtures.
    configured: bool,
}

impl ProjectRegistry {
    /// Production entry point. `FLUID_CODING_HOME` and `FLUID_PROJECTS_INDEX` keep tests and local
    /// experiments away from the real home directory.
    pub(crate) fn from_env(workspace: &Path) -> Result<Self, RegistryError> {
        let home = std::env::var_os("FLUID_CODING_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| workspace.join(".fluid-home"));
        let index = std::env::var_os("FLUID_PROJECTS_INDEX").map(PathBuf::from);
        Self::discover(workspace, home, index)
    }

    /// Explicit-home entry point used by tests; never reads the real home directory.
    #[cfg(test)]
    pub(crate) fn in_home(workspace: &Path, home: PathBuf) -> Result<Self, RegistryError> {
        Self::discover(workspace, home, None)
    }

    fn discover(
        workspace: &Path,
        home: PathBuf,
        index_override: Option<PathBuf>,
    ) -> Result<Self, RegistryError> {
        let index_path = index_override.unwrap_or_else(|| home.join(PROJECTS_INDEX_PATH));
        let index = read_json::<ProjectIndex>(&index_path)?.unwrap_or_else(|| ProjectIndex {
            version: 1,
            projects: Vec::new(),
            active_id: None,
        });
        index.validate()?;

        let mut projects = BTreeMap::new();
        let mut workspace_id = None;
        for entry in &index.projects {
            let root = PathBuf::from(&entry.root);
            if let Some(project) = read_project(&root, entry.active_repo.as_deref())? {
                workspace_id = if root == workspace {
                    Some(project.id.clone())
                } else {
                    workspace_id
                };
                projects.insert(project.id.clone(), project);
            }
        }
        if workspace_id.is_none() {
            if let Some(project) = read_project(workspace, None)? {
                workspace_id = Some(project.id.clone());
                projects.insert(project.id.clone(), project);
            }
        }
        let configured = !projects.is_empty();
        if !configured {
            let fallback = fallback_project(workspace)?;
            projects.insert(fallback.id.clone(), fallback);
        }
        let active_id = index
            .active_id
            .filter(|id| projects.contains_key(id))
            .or(workspace_id)
            .or_else(|| projects.keys().next().cloned())
            .unwrap_or_default();
        Ok(Self {
            index_path,
            projects,
            active_id,
            configured,
        })
    }

    pub(crate) fn list(&self) -> Vec<Project> {
        self.projects.values().cloned().collect()
    }

    pub(crate) fn get(&self, id: &str) -> Option<Project> {
        self.projects.get(id).cloned()
    }

    pub(crate) fn active(&self) -> Option<Project> {
        self.get(&self.active_id)
    }

    /// Whether the active project was configured by the user rather than synthesised for the demo.
    pub(crate) fn is_configured(&self) -> bool {
        self.configured
    }

    #[cfg(test)]
    pub(crate) fn active_id(&self) -> &str {
        &self.active_id
    }

    /// Leaves no project active, the state `active()` answers `None` for.
    #[cfg(test)]
    pub(crate) fn clear_active(&mut self) {
        self.active_id.clear();
    }

    pub(crate) fn repos(&self, id: &str) -> Option<Vec<Repo>> {
        self.get(id).map(|project| project.repos)
    }

    pub(crate) fn activate(&mut self, id: &str) -> Result<Project, RegistryError> {
        let project = self
            .get(id)
            .ok_or_else(|| RegistryError::NotFound(id.to_string()))?;
        self.active_id = project.id.clone();
        self.persist_index()?;
        Ok(project)
    }

    pub(crate) fn upsert(
        &mut self,
        request: CreateProjectRequest,
    ) -> Result<Project, RegistryError> {
        let root = absolute_root(&request.root)?;
        let id = request.id.clone();
        let active_repo = request.active_repo.clone();
        let mut manifest = request.into_manifest();
        // A create or setup that does not mention `verification` must not wipe the one on file, but only
        // for the same checkout: a test command is trusted for the root it was written for, never carried
        // over to another root under the same id.
        if manifest.settings.verification.is_none() {
            let same_root = root.to_string_lossy();
            manifest.settings.verification = self
                .projects
                .get(&id)
                .filter(|existing| existing.workspace_root == same_root)
                .and_then(|existing| existing.settings.verification.clone());
        }
        if manifest.settings.ai_review.is_none() {
            let same_root = root.to_string_lossy();
            manifest.settings.ai_review = self
                .projects
                .get(&id)
                .filter(|existing| existing.workspace_root == same_root)
                .and_then(|existing| existing.settings.ai_review.clone());
        }
        let project =
            manifest.into_project(root.to_string_lossy().to_string(), active_repo.as_deref())?;
        write_project(&project)?;
        // One checkout has one definition: drop stale entries that pointed at the same root.
        let root_key = project.workspace_root.clone();
        self.projects.retain(|existing_id, existing| {
            existing.workspace_root != root_key || *existing_id == id
        });
        self.projects.insert(id.clone(), project.clone());
        self.active_id = id;
        self.persist_index()?;
        Ok(project)
    }

    pub(crate) fn patch(
        &mut self,
        id: &str,
        patch: ProjectPatch,
    ) -> Result<Project, RegistryError> {
        let mut project = self
            .get(id)
            .ok_or_else(|| RegistryError::NotFound(id.to_string()))?;
        if let Some(name) = patch.name {
            project.name = name;
        }
        if let Some(kind) = patch.kind {
            project.kind = kind;
        }
        if let Some(config) = patch.pharo_config {
            project.pharo_config = Some(config);
        }
        if let Some(repos) = patch.repos {
            project.repos = repos;
        }
        if let Some(mut settings) = patch.settings {
            // The settings panel does not know the verification block: a patch without it keeps it.
            if settings.verification.is_none() {
                settings.verification = project.settings.verification.take();
            }
            if settings.ai_review.is_none() {
                settings.ai_review = project.settings.ai_review.take();
            }
            project.settings = settings;
        }
        if let Some(relations) = patch.relations {
            project.relations = relations;
        }
        if !project
            .repos
            .iter()
            .any(|repo| repo.key == project.active_repo)
        {
            project.active_repo = project
                .repos
                .first()
                .map(|repo| repo.key.clone())
                .unwrap_or_default();
        }
        if let Some(active_repo) = patch.active_repo {
            project.active_repo = active_repo;
        }
        project.validate()?;
        write_project(&project)?;
        self.projects.insert(id.to_string(), project.clone());
        self.persist_index()?;
        Ok(project)
    }

    fn persist_index(&self) -> Result<(), RegistryError> {
        let index = ProjectIndex {
            version: 1,
            projects: self
                .list()
                .into_iter()
                .map(|project| ProjectRef {
                    id: project.id,
                    name: project.name,
                    root: project.workspace_root,
                    active_repo: Some(project.active_repo),
                })
                .collect(),
            active_id: Some(self.active_id.clone()),
        };
        index.validate()?;
        write_json(&self.index_path, &index)
    }
}
