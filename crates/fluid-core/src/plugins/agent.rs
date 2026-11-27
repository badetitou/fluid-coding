use super::{PluginError, PluginManifest, edit::PatchProposal};
use crate::sessions::{ToolActivity, ToolStatus};
use serde::{Deserialize, Serialize};
use std::{future::Future, pin::Pin, sync::Arc};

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

/// What an agent reports while it runs, before its final answer exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentEvent {
    /// Answer text as it is produced. Each event carries the next fragment, not the whole text.
    Text(String),
    /// A tool call started.
    ToolStarted(ToolActivity),
    /// A tool call returned, or failed. Only `status`, `output` and the id are meaningful here.
    ToolFinished {
        id: String,
        status: ToolStatus,
        output: Option<String>,
    },
}

/// Receives progress while a run is still going. Implementations must not block for long: they are
/// called from the thread that reads the agent's output.
pub trait AgentProgress: Send + Sync {
    fn emit(&self, event: AgentEvent);
}

/// One port for MCP, opencode, Claude Code, the in-app agent and test doubles.
/// The object-safe boxed future keeps `dyn AgentPort` usable without `async-trait`.
pub trait AgentPort: Send + Sync {
    fn manifest(&self) -> PluginManifest;

    fn run<'a>(
        &'a self,
        request: &'a AgentRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>>;

    /// Runs with live progress. Adapters that cannot stream keep the default: the answer arrives
    /// whole at the end and no progress is reported.
    fn run_with_progress<'a>(
        &'a self,
        request: &'a AgentRequest,
        _progress: Arc<dyn AgentProgress>,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        self.run(request)
    }
}

/// What a running turn has shown so far, built from its progress events. Text between tool calls
/// becomes separate segments; a tool's result is attached to the tool that started it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunProgress {
    segments: Vec<String>,
    current: String,
    tools: Vec<ToolActivity>,
}

impl RunProgress {
    pub fn apply(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::Text(fragment) => self.current.push_str(&fragment),
            AgentEvent::ToolStarted(tool) => {
                self.close_segment();
                if !self.tools.iter().any(|known| known.id == tool.id) {
                    self.tools.push(tool);
                }
            }
            AgentEvent::ToolFinished { id, status, output } => {
                if let Some(tool) = self.tools.iter_mut().find(|tool| tool.id == id) {
                    tool.status = status;
                    tool.output = output;
                }
            }
        }
    }

    /// The text so far, one entry per segment, the open segment last.
    pub fn messages(&self) -> Vec<String> {
        let mut messages = self.segments.clone();
        if !self.current.trim().is_empty() {
            messages.push(self.current.trim_end().to_string());
        }
        messages
    }

    pub fn tools(&self) -> &[ToolActivity] {
        &self.tools
    }

    fn close_segment(&mut self) {
        let text = std::mem::take(&mut self.current);
        if !text.trim().is_empty() {
            self.segments.push(text.trim_end().to_string());
        }
    }
}

#[cfg(test)]
mod progress_tests {
    use super::*;

    fn tool(id: &str) -> ToolActivity {
        ToolActivity {
            id: id.into(),
            name: "Read".into(),
            summary: "src/lib.rs".into(),
            status: ToolStatus::Running,
            output: None,
        }
    }

    #[test]
    fn text_before_and_after_a_tool_call_forms_two_segments() {
        let mut progress = RunProgress::default();
        progress.apply(AgentEvent::Text("Let me look".into()));
        progress.apply(AgentEvent::Text(" first.\n".into()));
        progress.apply(AgentEvent::ToolStarted(tool("t1")));
        progress.apply(AgentEvent::ToolFinished {
            id: "t1".into(),
            status: ToolStatus::Done,
            output: Some("fn main".into()),
        });
        progress.apply(AgentEvent::Text("It works.".into()));
        assert_eq!(progress.messages(), ["Let me look first.", "It works."]);
        assert_eq!(progress.tools()[0].status, ToolStatus::Done);
        assert_eq!(progress.tools()[0].output.as_deref(), Some("fn main"));
    }

    #[test]
    fn a_repeated_start_does_not_duplicate_the_tool() {
        let mut progress = RunProgress::default();
        progress.apply(AgentEvent::ToolStarted(tool("t1")));
        progress.apply(AgentEvent::ToolStarted(tool("t1")));
        assert_eq!(progress.tools().len(), 1);
    }

    #[test]
    fn a_result_for_an_unknown_tool_is_ignored() {
        let mut progress = RunProgress::default();
        progress.apply(AgentEvent::ToolFinished {
            id: "ghost".into(),
            status: ToolStatus::Failed,
            output: None,
        });
        assert!(progress.tools().is_empty());
        assert!(progress.messages().is_empty());
    }
}
