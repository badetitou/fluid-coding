//! Pure parsing of an installed `.fluid/plugins/<id>/plugin.json`. The I/O layer reads the files;
//! this module decides what each one is.

use super::{
    CURRENT_CONTRACT_VERSION, PluginHost, PluginKind, PluginManifest, PluginRefusal,
    PluginRefusalCode, PluginRuntime,
};
use crate::plugins::review_tab::{ReviewTabPluginFile, parse_review_tab_manifest};

fn refusal(path: &str, code: PluginRefusalCode, message: impl Into<String>) -> PluginRefusal {
    PluginRefusal {
        path: path.to_string(),
        code,
        message: message.into(),
    }
}

fn is_port(kind: &serde_json::Value) -> bool {
    serde_json::from_value::<PluginKind>(kind.clone()).is_ok()
}

/// A `plugin.json` is a [`PluginManifest`] when its `kind` names a port. Manifests written before
/// the ports existed carry a review-tab `kind` (`changes`, `structure-graph`, ...); they are the
/// View port's renderer-by-kind shape, so they load as `view` plugins on the `web` runtime.
pub fn parse_installed_manifest(
    file: &ReviewTabPluginFile,
) -> Result<PluginManifest, PluginRefusal> {
    let path = file.path.as_str();
    let text = file
        .contents
        .as_ref()
        .map_err(|reason| refusal(path, PluginRefusalCode::Unreadable, reason.clone()))?;
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|error| refusal(path, PluginRefusalCode::InvalidJson, error.to_string()))?;
    if value.get("kind").is_some_and(is_port) {
        return serde_json::from_value(value)
            .map_err(|error| refusal(path, PluginRefusalCode::InvalidManifest, error.to_string()));
    }
    let tab = parse_review_tab_manifest(text)
        .map_err(|error| refusal(path, PluginRefusalCode::InvalidManifest, error.message))?;
    let renderer = serde_json::to_value(tab.kind).unwrap_or_default();
    Ok(PluginManifest {
        id: tab.id,
        label: tab.title,
        kind: PluginKind::View,
        version: tab.version,
        capabilities: tab.capabilities.iter().map(ToString::to_string).collect(),
        config: Some(serde_json::json!({ "renderer": renderer })),
        runtime: PluginRuntime::Web,
        host: PluginHost::Web,
        entry: String::new(),
        permissions: Vec::new(),
        slots: vec!["review.tab".to_string()],
        contract_version: CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: None,
    })
}
