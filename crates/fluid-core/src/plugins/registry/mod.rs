mod error;
mod inspect;
mod installed;
mod manifest;
#[cfg(test)]
mod tests;
mod view;

use std::sync::Arc;

pub use error::*;
pub use inspect::*;
pub use installed::parse_installed_manifest;
pub use manifest::*;
pub use view::*;

use crate::plugins::{
    AgentPort, AnalysisPort, ForgePort, ResolvedView, ToolsPort, WorkspacePort,
    review_tab::ReviewTabPluginFile,
};

/// The implementation a plugin is bound to, one variant per port. A View is data (a renderer and a
/// binding), not a trait object. `bind` refuses a handle whose port differs from the manifest's kind.
#[derive(Clone)]
pub enum PortHandle {
    Agent(Arc<dyn AgentPort>),
    Analysis(Arc<dyn AnalysisPort>),
    Forge(Arc<dyn ForgePort>),
    Tools(Arc<dyn ToolsPort>),
    View(ResolvedView),
    Workspace(Arc<dyn WorkspacePort>),
}

impl PortHandle {
    pub fn kind(&self) -> PluginKind {
        match self {
            Self::Agent(_) => PluginKind::Agent,
            Self::Analysis(_) => PluginKind::Analysis,
            Self::Forge(_) => PluginKind::Forge,
            Self::Tools(_) => PluginKind::Tools,
            Self::View(_) => PluginKind::View,
            Self::Workspace(_) => PluginKind::Workspace,
        }
    }
}

struct Entry {
    manifest: PluginManifest,
    source: PluginSource,
    handle: Option<PortHandle>,
    /// Why a listed plugin has no implementation, when the caller that tried to bind it knows.
    unbound_reason: Option<String>,
}

/// The kernel's one plugin registry (ADR-0064). Built-in and installed plugins register through the
/// same path; routes look plugins up here and nowhere else. Ids are unique across all six ports.
/// The core stores manifests and trait objects and never performs I/O.
#[derive(Default)]
pub struct PluginRegistry {
    entries: Vec<Entry>,
}

impl PluginRegistry {
    /// Validates, then registers a manifest with no implementation: it is listed, not executable.
    pub fn register(
        &mut self,
        manifest: PluginManifest,
        source: PluginSource,
    ) -> Result<(), PluginRegistryError> {
        manifest.validate()?;
        if !manifest.kind.accepts_from(manifest.runtime, source) {
            return Err(PluginRegistryError::RuntimeNotAccepted {
                id: manifest.id,
                kind: manifest.kind,
                runtime: manifest.runtime,
            });
        }
        if self
            .entries
            .iter()
            .any(|entry| entry.manifest.id == manifest.id)
        {
            return Err(PluginRegistryError::DuplicateId { id: manifest.id });
        }
        self.entries.push(Entry {
            manifest,
            source,
            handle: None,
            unbound_reason: None,
        });
        Ok(())
    }

    /// Records why a registered plugin could not be bound; listings show it. No-op for an unknown id.
    pub fn note_unbound(&mut self, id: &str, reason: impl Into<String>) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.manifest.id == id && entry.handle.is_none())
        {
            entry.unbound_reason = Some(reason.into());
        }
    }

    /// Registers a manifest together with the implementation of its port.
    /// Nothing is registered when the handle's port differs from the manifest's kind.
    pub fn register_bound(
        &mut self,
        manifest: PluginManifest,
        source: PluginSource,
        handle: PortHandle,
    ) -> Result<(), PluginRegistryError> {
        if handle.kind() != manifest.kind {
            return Err(PluginRegistryError::HandleMismatch {
                id: manifest.id,
                kind: manifest.kind,
                handle: handle.kind(),
            });
        }
        let id = manifest.id.clone();
        self.register(manifest, source)?;
        self.bind(&id, handle)
    }

    /// Attaches an implementation to an already registered manifest, replacing a previous one.
    pub fn bind(&mut self, id: &str, handle: PortHandle) -> Result<(), PluginRegistryError> {
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry.manifest.id == id)
            .ok_or_else(|| PluginRegistryError::UnknownPlugin { id: id.to_string() })?;
        if entry.manifest.kind != handle.kind() {
            return Err(PluginRegistryError::HandleMismatch {
                id: id.to_string(),
                kind: entry.manifest.kind,
                handle: handle.kind(),
            });
        }
        entry.handle = Some(handle);
        entry.unbound_reason = None;
        Ok(())
    }

    /// Registers every readable installed manifest. A refused one is returned, the others still load.
    pub fn load_installed(&mut self, files: &[ReviewTabPluginFile]) -> Vec<PluginRefusal> {
        let mut refused = Vec::new();
        for file in files {
            let result = parse_installed_manifest(file).and_then(|manifest| {
                self.register(manifest, PluginSource::Installed)
                    .map_err(|error| PluginRefusal {
                        path: file.path.clone(),
                        code: error.code(),
                        message: error.to_string(),
                    })
            });
            refused.extend(result.err());
        }
        refused
    }

    /// Drops a built-in plugin the user switched off. Installed plugins are never read when off, so
    /// only built-ins need this. Returns whether one was removed.
    pub fn remove_builtin(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|entry| !(entry.manifest.id == id && entry.source == PluginSource::Builtin));
        self.entries.len() != before
    }

    pub fn manifest(&self, id: &str) -> Option<&PluginManifest> {
        self.entries
            .iter()
            .map(|entry| &entry.manifest)
            .find(|manifest| manifest.id == id)
    }

    /// Manifests of one port, in registration order.
    pub fn manifests(&self, kind: PluginKind) -> impl Iterator<Item = &PluginManifest> {
        self.entries
            .iter()
            .map(|entry| &entry.manifest)
            .filter(move |manifest| manifest.kind == kind)
    }

    /// Every manifest, in registration order.
    pub fn all_manifests(&self) -> Vec<PluginManifest> {
        self.entries
            .iter()
            .map(|entry| entry.manifest.clone())
            .collect()
    }

    pub fn ids(&self, kind: PluginKind) -> Vec<&str> {
        self.manifests(kind)
            .map(|manifest| manifest.id.as_str())
            .collect()
    }

    fn handle(&self, id: &str) -> Option<&PortHandle> {
        self.entries
            .iter()
            .find(|entry| entry.manifest.id == id)?
            .handle
            .as_ref()
    }

    /// The agent bound to `id`; `None` when it is absent, unbound or not an agent.
    pub fn agent(&self, id: &str) -> Option<Arc<dyn AgentPort>> {
        match self.handle(id)? {
            PortHandle::Agent(agent) => Some(agent.clone()),
            _ => None,
        }
    }

    /// The forge bound to `id`; `None` when it is absent, unbound or not a forge.
    pub fn forge(&self, id: &str) -> Option<Arc<dyn ForgePort>> {
        match self.handle(id)? {
            PortHandle::Forge(forge) => Some(forge.clone()),
            _ => None,
        }
    }

    /// The analysis bound to `id`; `None` when it is absent, unbound or not an analysis.
    pub fn analysis(&self, id: &str) -> Option<Arc<dyn AnalysisPort>> {
        match self.handle(id)? {
            PortHandle::Analysis(analysis) => Some(analysis.clone()),
            _ => None,
        }
    }

    /// The first bound Workspace plugin, in registration order: the one the kernel talks to the
    /// repository through. `None` when no Workspace plugin is bound.
    pub fn workspace(&self) -> Option<Arc<dyn WorkspacePort>> {
        self.entries.iter().find_map(|entry| match &entry.handle {
            Some(PortHandle::Workspace(workspace)) => Some(workspace.clone()),
            _ => None,
        })
    }

    /// The renderer and binding of the View bound to `id`.
    pub fn resolved_view(&self, id: &str) -> Option<ResolvedView> {
        match self.handle(id)? {
            PortHandle::View(view) => Some(view.clone()),
            _ => None,
        }
    }

    pub fn source_of(&self, id: &str) -> Option<PluginSource> {
        self.entries
            .iter()
            .find(|entry| entry.manifest.id == id)
            .map(|entry| entry.source)
    }

    pub fn unbound_reason_of(&self, id: &str) -> Option<String> {
        self.entries
            .iter()
            .find(|entry| entry.manifest.id == id)
            .and_then(|entry| entry.unbound_reason.clone())
    }

    /// Every bound Tools plugin, in registration order.
    pub fn tool_servers(&self) -> Vec<Arc<dyn ToolsPort>> {
        self.entries
            .iter()
            .filter_map(|entry| match &entry.handle {
                Some(PortHandle::Tools(tools)) => Some(tools.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn is_bound(&self, id: &str) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.manifest.id == id && entry.handle.is_some())
    }

    /// The listing the API serves: all six ports, each with its accepted runtimes and plugins.
    pub fn view(&self, refused: Vec<PluginRefusal>) -> PluginRegistryView {
        let ports = PluginKind::ALL
            .iter()
            .map(|&kind| PortListing {
                kind,
                runtimes: kind.accepted_runtimes().to_vec(),
                plugins: self
                    .entries
                    .iter()
                    .filter(|entry| entry.manifest.kind == kind)
                    .map(|entry| PluginEntry {
                        manifest: entry.manifest.clone(),
                        source: entry.source,
                        bound: entry.handle.is_some(),
                        unbound_reason: entry.unbound_reason.clone(),
                    })
                    .collect(),
            })
            .collect();
        PluginRegistryView { ports, refused }
    }
}
