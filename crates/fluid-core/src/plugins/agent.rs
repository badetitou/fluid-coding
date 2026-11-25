use super::{PluginError, PluginManifest, edit::PatchProposal};
use serde::{Deserialize, Serialize};
use std::{future::Future, pin::Pin};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TrustMode {
    #[default]
    Propose,
    Edit,
    Auto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub task_key: String,
    pub prompt: String,
    #[serde(default)]
    pub trust: TrustMode,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentResponse {
    pub agent: String,
    pub session: String,
    #[serde(default)]
    pub patches: Vec<PatchProposal>,
    #[serde(default)]
    pub messages: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrative: Option<String>,
}

/// One port for MCP, opencode, Claude Code, the in-app agent and test doubles.
/// The object-safe boxed future keeps `dyn AgentPort` usable without `async-trait`.
pub trait AgentPort: Send + Sync {
    fn manifest(&self) -> PluginManifest;

    fn run<'a>(
        &'a self,
        request: &'a AgentRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>>;
}
