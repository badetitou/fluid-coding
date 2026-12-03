mod manifest;
#[cfg(test)]
mod tests;

pub use manifest::*;

/// A tiny, dependency-free plugin registry. Plugins are registered by adapters at composition time;
/// the core only stores trait objects and never performs I/O itself.
#[derive(Default)]
pub struct PluginRegistry {
    agents: Vec<String>,
    languages: Vec<String>,
    narratives: Vec<String>,
    editors: Vec<String>,
    forges: Vec<String>,
    analyses: Vec<String>,
}

impl PluginRegistry {
    /// Discovery path: validate before activation. Invalid plugins fail in isolation.
    pub fn try_register(&mut self, manifest: &PluginManifest) -> Result<(), PluginError> {
        manifest.validate()?;
        self.register(manifest);
        Ok(())
    }

    pub fn register(&mut self, manifest: &PluginManifest) {
        let list = match manifest.kind {
            PluginKind::Agent => &mut self.agents,
            PluginKind::Language => &mut self.languages,
            PluginKind::Narrative => &mut self.narratives,
            PluginKind::Editor => &mut self.editors,
            PluginKind::Forge => &mut self.forges,
            PluginKind::Analysis => &mut self.analyses,
        };
        if !list.contains(&manifest.id) {
            list.push(manifest.id.clone());
        }
    }

    pub fn ids(&self, kind: PluginKind) -> &[String] {
        match kind {
            PluginKind::Agent => &self.agents,
            PluginKind::Language => &self.languages,
            PluginKind::Narrative => &self.narratives,
            PluginKind::Editor => &self.editors,
            PluginKind::Forge => &self.forges,
            PluginKind::Analysis => &self.analyses,
        }
    }
}
