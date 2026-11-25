//! Optional narrative enrichment. A Change Brief is complete without it: text produced here is
//! attribution-only and is never used as evidence for graph, impact, checks or tags.

mod cli;
mod deterministic;

pub(crate) use cli::CliNarrative;
pub(crate) use deterministic::DeterministicNarrative;

use fluid_core::{NarrativePort, PluginManifest};

pub(crate) const DETERMINISTIC_ID: &str = "deterministic";
pub(crate) const CLI_ID: &str = "cli";
pub(crate) const LLM_CMD_ENV: &str = "FLUID_LLM_CMD";
pub(crate) const DEFAULT_LLM_CMD: &str = "claude -p";

/// Serializable manifests advertised by `GET /api/narrative/plugins`.
pub(crate) fn registry() -> Vec<PluginManifest> {
    vec![DeterministicNarrative.manifest(), CliNarrative.manifest()]
}

pub(crate) fn build(id: &str) -> Option<Box<dyn NarrativePort>> {
    match id {
        DETERMINISTIC_ID => Some(Box::new(DeterministicNarrative)),
        CLI_ID => Some(Box::new(CliNarrative)),
        _ => None,
    }
}

fn limit_words(text: &str, max_words: usize) -> String {
    if max_words == 0 {
        return text.trim().to_string();
    }
    text.split_whitespace()
        .take(max_words)
        .collect::<Vec<_>>()
        .join(" ")
}
