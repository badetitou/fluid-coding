//! Offline fallback: a short sentence derived only from deterministic facts. No LLM, no I/O.

use std::{future::Future, pin::Pin};

use fluid_core::{
    CURRENT_CONTRACT_VERSION, NarrativePort, NarrativeRequest, NarrativeResponse, PluginError,
    PluginHost, PluginKind, PluginManifest, PluginRuntime,
};
use serde_json::Value;

use super::{DETERMINISTIC_ID, limit_words};

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DeterministicNarrative;

impl NarrativePort for DeterministicNarrative {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: DETERMINISTIC_ID.into(),
            label: "Deterministic narrative".into(),
            kind: PluginKind::Narrative,
            version: "0.1.0".into(),
            capabilities: vec!["offline".into(), "facts-only".into()],
            config: None,
            runtime: PluginRuntime::Native,
            host: PluginHost::Server,
            entry: String::new(),
            permissions: Vec::new(),
            slots: Vec::new(),
            contract_version: CURRENT_CONTRACT_VERSION,
        }
    }

    fn narrate<'a>(
        &'a self,
        request: &'a NarrativeRequest,
    ) -> Pin<Box<dyn Future<Output = Result<NarrativeResponse, PluginError>> + Send + 'a>> {
        Box::pin(async move {
            Ok(NarrativeResponse {
                text: fallback_text(&request.facts, &request.tone, request.max_words),
                provider: DETERMINISTIC_ID.into(),
                model: "none".into(),
                deterministic: true,
            })
        })
    }
}

fn len_at(value: &Value, path: &[&str]) -> usize {
    let mut current = value;
    for key in path {
        match current.get(*key) {
            Some(next) => current = next,
            None => return 0,
        }
    }
    current.as_array().map_or(0, Vec::len)
}

fn string_at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut current = value;
    for key in path {
        current = current.get(*key)?;
    }
    current.as_str()
}

fn failed_checks(facts: &Value) -> usize {
    facts
        .get("checks")
        .and_then(Value::as_array)
        .map_or(0, |checks| {
            checks
                .iter()
                .filter(|check| check.get("status").and_then(Value::as_str) == Some("fail"))
                .count()
        })
}

fn fallback_text(facts: &Value, tone: &str, max_words: usize) -> String {
    let files = len_at(facts, &["files"]).max(len_at(facts, &["changedFiles"]));
    let cells = len_at(facts, &["cells", "changed"]).max(len_at(facts, &["changedCells"]));
    let checks = failed_checks(facts);
    let risk = string_at(facts, &["risk", "level"]).or_else(|| string_at(facts, &["riskLevel"]));

    let mut parts = Vec::new();
    if files > 0 {
        parts.push(format!(
            "{files} file{} changed",
            if files == 1 { "" } else { "s" }
        ));
    }
    if cells > 0 {
        parts.push(format!(
            "{cells} cell{} impacted",
            if cells == 1 { "" } else { "s" }
        ));
    }
    if checks > 0 {
        parts.push(format!(
            "{checks} check{} failing",
            if checks == 1 { "" } else { "s" }
        ));
    }
    if let Some(level) = risk {
        parts.push(format!("risk is {level}"));
    }
    let mut text = if parts.is_empty() {
        "No structural facts were supplied.".to_string()
    } else {
        format!("{}.", parts.join("; "))
    };
    if tone.eq_ignore_ascii_case("review") {
        text.push_str(" Review before applying.");
    }
    limit_words(&text, max_words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(facts: Value, tone: &str, max_words: usize) -> NarrativeRequest {
        NarrativeRequest {
            facts,
            tone: tone.into(),
            max_words,
        }
    }

    #[test]
    fn manifest_declares_a_native_offline_plugin_with_no_permissions() {
        let manifest = DeterministicNarrative.manifest();
        manifest.validate().expect("valid manifest");
        assert_eq!(manifest.runtime, PluginRuntime::Native);
        assert_eq!(manifest.host, PluginHost::Server);
        assert_eq!(manifest.entry, "");
        assert!(manifest.permissions.is_empty());
        assert_eq!(manifest.contract_version, CURRENT_CONTRACT_VERSION);
    }

    #[tokio::test]
    async fn summarizes_only_deterministic_facts() {
        let request = request(
            serde_json::json!({
                "files": [{ "path": "a.ts" }, { "path": "b.ts" }],
                "cells": { "changed": ["business:tags"] },
                "checks": [{ "status": "fail" }],
                "risk": { "level": "medium" }
            }),
            "concise",
            0,
        );
        let response = DeterministicNarrative
            .narrate(&request)
            .await
            .expect("deterministic narrative");
        assert!(response.text.contains("2 files changed"));
        assert!(response.text.contains("1 cell impacted"));
        assert!(response.text.contains("1 check failing"));
        assert!(response.text.contains("risk is medium"));
        assert!(response.deterministic);
        assert_eq!(response.provider, DETERMINISTIC_ID);
        assert_eq!(response.model, "none");
    }

    #[tokio::test]
    async fn empty_facts_and_word_limit_stay_short() {
        let limited = request(serde_json::json!({}), "review", 3);
        let first = DeterministicNarrative
            .narrate(&limited)
            .await
            .expect("deterministic narrative");
        assert_eq!(first.text.split_whitespace().count(), 3);
        assert!(first.deterministic);

        let plain_request = request(serde_json::json!({}), "concise", 0);
        let plain = DeterministicNarrative
            .narrate(&plain_request)
            .await
            .expect("deterministic narrative");
        assert_eq!(plain.text, "No structural facts were supplied.");
    }
}
