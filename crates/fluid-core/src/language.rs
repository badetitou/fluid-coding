use serde::{Deserialize, Serialize};

/// A language provider is the plugin seam for code intelligence. The manifest is serializable so the
/// server can expose it to the UI and the plugin host; the runtime implementation lives in
/// `fluid-index` (static) or an adapter (live, e.g. Pharo over PLexus/MCP).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanguageProvider {
    pub id: String,
    pub label: String,
    pub languages: Vec<String>,
    pub mode: ProviderMode,
    #[serde(default)]
    pub capabilities: ProviderCapabilities,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ProviderMode {
    Static,
    Live,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    #[serde(default)]
    pub symbols: bool,
    #[serde(default)]
    pub relations: bool,
    #[serde(default)]
    pub impact: bool,
    #[serde(default)]
    pub tests: bool,
    #[serde(default)]
    pub eval: bool,
    #[serde(default)]
    pub refactor: bool,
    #[serde(default)]
    pub history: bool,
    #[serde(default)]
    pub images: bool,
    #[serde(default)]
    pub writes: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_pharo_provider_round_trips() {
        let provider = LanguageProvider {
            id: "pharo-live".into(),
            label: "Pharo (live image)".into(),
            languages: vec!["pharo".into()],
            mode: ProviderMode::Live,
            capabilities: ProviderCapabilities {
                symbols: true,
                relations: true,
                tests: true,
                eval: true,
                images: true,
                writes: true,
                ..ProviderCapabilities::default()
            },
            config: Some(serde_json::json!({ "mode": "plexus", "project": "." })),
        };
        let json = serde_json::to_string(&provider).expect("serialize");
        assert!(json.contains("\"mode\":\"live\""));
        let decoded: LanguageProvider = serde_json::from_str(&json).expect("deserialize");
        assert!(decoded.capabilities.images);
    }
}
