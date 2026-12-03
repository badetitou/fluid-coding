mod error;
mod installed;
mod manifest;
#[cfg(test)]
mod tests;
mod view;

use std::sync::Arc;

pub use error::*;
pub use installed::parse_installed_manifest;
pub use manifest::*;
pub use view::*;

use crate::plugins::{AgentPort, ForgePort, review_tab::ReviewTabPluginFile};

/// The implementation a plugin is bound to, one variant per port that has a trait. Analysis, View,
/// Tools and Workspace gain a variant when their trait lands (R4b-R4e); until then their plugins are
/// listed unbound. `bind` refuses a handle whose port differs from the manifest's kind.
#[derive(Clone)]
pub enum PortHandle {
    Agent(Arc<dyn AgentPort>),
    Forge(Arc<dyn ForgePort>),
}

impl PortHandle {
    pub fn kind(&self) -> PluginKind {
        match self {
            Self::Agent(_) => PluginKind::Agent,
            Self::Forge(_) => PluginKind::Forge,
        }
    }
}

struct Entry {
    manifest: PluginManifest,
    source: PluginSource,
    handle: Option<PortHandle>,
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
        });
        Ok(())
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
            PortHandle::Forge(_) => None,
        }
    }

    /// The forge bound to `id`; `None` when it is absent, unbound or not a forge.
    pub fn forge(&self, id: &str) -> Option<Arc<dyn ForgePort>> {
        match self.handle(id)? {
            PortHandle::Forge(forge) => Some(forge.clone()),
            PortHandle::Agent(_) => None,
        }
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
                    })
                    .collect(),
            })
            .collect();
        PluginRegistryView { ports, refused }
    }
}
