use super::{CURRENT_CONTRACT_VERSION, PluginError, PluginHost, PluginManifest, PluginRuntime};
use crate::{CodeEntity, CodeRelation, LanguageProvider};

/// A language plugin turns source text into the shared graph vocabulary. Static providers run in
/// core/WASM; live providers (Pharo via MCP, LSP bridges) implement the same seam in upper layers.
pub trait LanguagePlugin: Send + Sync {
    fn manifest(&self) -> LanguageProvider;

    fn descriptor(&self) -> PluginManifest {
        let provider = self.manifest();
        PluginManifest {
            id: provider.id.clone(),
            label: provider.label.clone(),
            kind: super::PluginKind::Language,
            version: "0.1.0".into(),
            capabilities: vec!["symbols".into(), "relations".into()],
            config: provider.config.clone(),
            runtime: PluginRuntime::Native,
            host: PluginHost::Server,
            entry: String::new(),
            permissions: Vec::new(),
            slots: Vec::new(),
            contract_version: CURRENT_CONTRACT_VERSION,
        }
    }

    fn symbols(&self, path: &str, source: &str) -> Result<Vec<CodeEntity>, PluginError>;

    fn relations(&self, _path: &str, _source: &str) -> Result<Vec<CodeRelation>, PluginError> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests;
mod text;

pub(super) use text::*;
