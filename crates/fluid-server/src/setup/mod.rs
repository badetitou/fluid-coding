//! Filesystem-backed adapters for first-run setup. All writes happen in `apply`, never in
//! `propose`. The pure contracts live in `fluid_core::setup`.

mod adapter;
mod apply;
mod detect;
mod scan;

#[cfg(test)]
mod apply_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use fluid_core::{
    DetectedWorkspace, PluginKind, PluginManifest, PluginRegistry, ProjectIndex,
    SetupProjectSummary, SetupStatus, builtin_language_plugins,
};

use crate::{RegistryError, agents, llm};

pub(crate) use adapter::{EnrichmentInput, FilesystemSetup};
pub(crate) use apply::apply as apply_setup;
pub(crate) use detect::{detect_workspace, strip_chat_paths};
pub(crate) use scan::{SetupScan, resolve_root, scan};

pub(crate) const LLM_CMD_ENV: &str = "FLUID_LLM_CMD";

/// Locates the real project index without touching the demo/workspace loading path.
#[derive(Debug, Clone)]
pub(crate) struct SetupContext {
    index_path: PathBuf,
    workspace_root: PathBuf,
    launched_with_workspace: bool,
    project_selected: Arc<AtomicBool>,
}

impl SetupContext {
    pub(crate) fn from_env(workspace: &Path) -> Self {
        let launched_with_workspace = std::env::var_os("FLUID_WORKSPACE").is_some();
        let home = std::env::var_os("FLUID_CODING_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| workspace.join(".fluid-home"));
        let index_path = std::env::var_os("FLUID_PROJECTS_INDEX")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(fluid_core::PROJECTS_INDEX_PATH));
        Self {
            index_path,
            workspace_root: workspace.to_path_buf(),
            launched_with_workspace,
            project_selected: Arc::new(AtomicBool::new(false)),
        }
    }

    #[cfg(test)]
    pub(crate) fn in_home(home: PathBuf) -> Self {
        let workspace_root = std::env::var_os("FLUID_WORKSPACE")
            .map(PathBuf::from)
            .or_else(|| home.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            index_path: home.join(fluid_core::PROJECTS_INDEX_PATH),
            workspace_root,
            launched_with_workspace: true,
            project_selected: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(crate) fn index_path(&self) -> &Path {
        &self.index_path
    }

    /// The real project this app process was launched against, never a tab-local guess.
    pub(crate) fn detected_workspace(&self) -> Option<DetectedWorkspace> {
        if !self.launched_with_workspace {
            return None;
        }
        let detected = detect_workspace(&self.workspace_root);
        (!detected.root.is_empty()).then_some(detected)
    }

    pub(crate) fn mark_project_selected(&self) {
        self.project_selected.store(true, Ordering::Release);
    }

    fn requires_project_selection(&self) -> bool {
        !self.launched_with_workspace && !self.project_selected.load(Ordering::Acquire)
    }

    /// The real index, not the synthesized fallback project used by the demo registry.
    pub(crate) fn index(&self) -> Result<ProjectIndex, RegistryError> {
        let index = match fs::read_to_string(&self.index_path) {
            Ok(text) => serde_json::from_str::<ProjectIndex>(&text).map_err(|error| {
                RegistryError::Json(format!("{}: {error}", self.index_path.display()))
            })?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => ProjectIndex {
                version: 1,
                projects: Vec::new(),
                active_id: None,
            },
            Err(error) => {
                return Err(RegistryError::Io(format!(
                    "{}: {error}",
                    self.index_path.display()
                )));
            }
        };
        index.validate()?;
        Ok(index)
    }

    pub(crate) fn status(
        &self,
        active_id: &str,
        llm_available: bool,
    ) -> Result<SetupStatus, RegistryError> {
        let index = self.index()?;
        let projects = index
            .projects
            .iter()
            .map(|entry| SetupProjectSummary {
                id: entry.id.clone(),
                name: entry.name.clone(),
                root: entry.root.clone(),
                active: entry.id == active_id,
            })
            .collect();
        let detected_workspace = self.detected_workspace();
        let needs_setup = detected_workspace
            .as_ref()
            .map(|workspace| !workspace.configured)
            .unwrap_or_else(|| index.projects.is_empty());
        Ok(SetupStatus {
            needs_setup,
            requires_project_selection: self.requires_project_selection(),
            projects,
            available_plugins: registry_manifests(),
            llm_available,
            detected_workspace,
        })
    }
}

/// Manifest list from the actual agent, language and narrative registries.
pub(crate) fn registry_manifests() -> Vec<PluginManifest> {
    let mut registry = PluginRegistry::default();
    let mut manifests = Vec::new();
    let mut add = |manifest: PluginManifest| {
        if registry.try_register(&manifest).is_ok() {
            manifests.push(manifest);
        }
    };
    for manifest in agents::registry() {
        add(manifest);
    }
    for plugin in builtin_language_plugins() {
        add(plugin.descriptor());
    }
    for manifest in llm::registry() {
        add(manifest);
    }
    for kind in [
        PluginKind::Agent,
        PluginKind::Language,
        PluginKind::Narrative,
        PluginKind::Editor,
    ] {
        for id in registry.ids(kind) {
            if !manifests.iter().any(|manifest| &manifest.id == id) {
                if let Some(manifest) = registry_manifest_by_id(id) {
                    manifests.push(manifest);
                }
            }
        }
    }
    manifests
}

fn registry_manifest_by_id(id: &str) -> Option<PluginManifest> {
    agents::registry()
        .into_iter()
        .chain(
            builtin_language_plugins()
                .iter()
                .map(|plugin| plugin.descriptor()),
        )
        .chain(llm::registry())
        .find(|manifest| manifest.id == id)
}

/// `FLUID_LLM_CMD` or the documented default `claude -p`. Used by status and enrichment.
pub(crate) fn llm_command() -> String {
    std::env::var(LLM_CMD_ENV)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "claude -p".to_string())
}

/// Availability is a PATH lookup only: no spawn, no network, no shell evaluation.
pub(crate) fn llm_available() -> bool {
    let program = llm_command();
    let program = program.split_whitespace().next().unwrap_or_default();
    if program.is_empty() {
        return false;
    }
    if program.contains('/') {
        return Path::new(program).is_file();
    }
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| is_executable(&dir.join(program)))
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}
