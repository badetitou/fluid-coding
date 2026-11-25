use super::{PluginError, PluginManifest};
use serde::{Deserialize, Serialize};
use std::{future::Future, pin::Pin};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NarrativeRequest {
    /// Deterministic facts from a Change Brief or task brief. The model never supplies facts.
    pub facts: serde_json::Value,
    #[serde(default)]
    pub tone: String,
    #[serde(default)]
    pub max_words: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NarrativeResponse {
    pub text: String,
    pub provider: String,
    pub model: String,
    /// True when no LLM was called and the text is a deterministic fallback.
    #[serde(default)]
    pub deterministic: bool,
}

/// Optional enrichment. The shell is complete without a narrative plugin registered.
pub trait NarrativePort: Send + Sync {
    fn manifest(&self) -> PluginManifest;

    fn narrate<'a>(
        &'a self,
        request: &'a NarrativeRequest,
    ) -> Pin<Box<dyn Future<Output = Result<NarrativeResponse, PluginError>> + Send + 'a>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrative_request_carries_only_facts_and_style() {
        let request = NarrativeRequest {
            facts: serde_json::json!({ "risk": "medium" }),
            tone: "concise".into(),
            max_words: 80,
        };
        let json = serde_json::to_string(&request).expect("serialize");
        assert!(json.contains("\"facts\""));
        assert!(json.contains("\"maxWords\":80"));
    }
}
