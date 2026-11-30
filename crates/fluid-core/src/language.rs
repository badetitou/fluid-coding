use serde::{Deserialize, Serialize};

use crate::projects::{DEFAULT_PHARO_COMMAND, DEFAULT_PHARO_PROJECT};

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

/// Manifest only: the live adapter that runs PLexus belongs in an upper layer. Capabilities describe
/// what the plugin host may call, not what this pure core implements.
pub fn pharo_live_manifest() -> LanguageProvider {
    LanguageProvider {
        id: "pharo-live".into(),
        label: "Pharo (live image)".into(),
        languages: vec!["pharo".into()],
        mode: ProviderMode::Live,
        capabilities: ProviderCapabilities {
            tests: true,
            eval: true,
            images: true,
            writes: true,
            ..ProviderCapabilities::default()
        },
        config: Some(serde_json::json!({
            "mode": "plexus",
            "command": DEFAULT_PHARO_COMMAND,
            "project": DEFAULT_PHARO_PROJECT,
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHARO_LIVE_FIXTURE: &str =
        include_str!("../../../fixtures/contracts/pharo-live-provider.json");

    #[test]
    fn shared_pharo_live_fixture_matches_the_manifest() {
        let value: serde_json::Value =
            serde_json::from_str(PHARO_LIVE_FIXTURE).expect("provider fixture json");
        let provider: LanguageProvider =
            serde_json::from_value(value.clone()).expect("provider fixture");
        assert_eq!(provider, pharo_live_manifest());
        assert_eq!(serde_json::to_value(&provider).expect("serialize"), value);
    }

    #[test]
    fn live_pharo_provider_round_trips() {
        let provider = pharo_live_manifest();
        let json = serde_json::to_string(&provider).expect("serialize");
        assert!(json.contains("\"mode\":\"live\""));
        let decoded: LanguageProvider = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(decoded, provider);
        assert!(decoded.capabilities.tests && decoded.capabilities.eval);
        assert!(decoded.capabilities.images && decoded.capabilities.writes);
        assert!(!decoded.capabilities.symbols && !decoded.capabilities.relations);
    }
}
