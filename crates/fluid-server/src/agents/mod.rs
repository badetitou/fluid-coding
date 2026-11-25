//! Agent adapters behind the pure `fluid_core::AgentPort` seam.
//!
//! Adapters may start a local CLI, but they never write repository files: they return patch
//! proposals only. The edit plugin is the authority for applying patches and creating checkpoints.

mod cli;
mod fake;

pub(crate) use cli::{ClaudeCodeAgent, OpencodeAgent};
pub(crate) use fake::FakeAgent;

use fluid_core::{AgentPort, PluginManifest};

pub(crate) const FAKE_ID: &str = "fake";
pub(crate) const OPENCODE_ID: &str = "opencode";
pub(crate) const CLAUDE_CODE_ID: &str = "claude-code";

/// Serializable manifests advertised by `GET /api/agents/plugins`.
pub(crate) fn registry() -> Vec<PluginManifest> {
    vec![
        FakeAgent.manifest(),
        OpencodeAgent.manifest(),
        ClaudeCodeAgent.manifest(),
    ]
}

pub(crate) fn build(id: &str) -> Option<Box<dyn AgentPort>> {
    match id {
        FAKE_ID => Some(Box::new(FakeAgent)),
        OPENCODE_ID => Some(Box::new(OpencodeAgent)),
        CLAUDE_CODE_ID => Some(Box::new(ClaudeCodeAgent)),
        _ => None,
    }
}

/// Advisory text in `AgentResponse.messages`; it never grants write permission by itself.
pub(crate) fn checkpoint_notice() -> String {
    "checkpoint requested; the edit plugin enforces checkpoints".to_string()
}
