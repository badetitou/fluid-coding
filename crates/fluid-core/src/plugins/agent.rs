use super::{PluginError, PluginManifest, edit::PatchProposal, trust::TrustMode};
use crate::sessions::{AgentQuestion, AgentTranscript, ToolActivity, ToolStatus};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, future::Future, pin::Pin, sync::Arc};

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
    /// Model chosen for this run in the chat selector. `None` keeps the provider's saved command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// External files the message refers to by path (ADR-0049). Empty for a plain message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<crate::AttachmentRef>,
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
    /// An event produced inside a sub-agent: `parent` is the id of the tool call that started it.
    Nested {
        parent: String,
        event: Box<AgentEvent>,
    },
    /// A tool call returned, or failed. Only `status`, `output` and the id are meaningful here.
    ToolFinished {
        id: String,
        status: ToolStatus,
        output: Option<String>,
    },
    /// The call `tool` asks the user a question and waits for the answer (ADR-0044).
    Question {
        tool: String,
        question: AgentQuestion,
    },
    /// The agent's own id for this run, known as soon as it exists. It is what the agent's traces
    /// carry, so session analysis can follow the run while it is still going.
    Session(String),
    /// Token usage the provider reported for the run, for agents that export no telemetry (ACP `end_turn` usage).
    Usage(crate::session_graph::TokenUsage),
    /// How full the agent's context is, as the provider reports it while the run goes on.
    Context(crate::sessions::ContextUsage),
}

/// The user's answer to a question an agent asked. `answer` is keyed by the question item's `key`:
/// one value for a single choice or typed answer, a list for a multiple choice.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QuestionAnswer {
    pub question_id: String,
    pub answer: BTreeMap<String, AnswerValue>,
}

/// One answered item: a single value or several chosen values.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum AnswerValue {
    One(String),
    Many(Vec<String>),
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

/// What a running turn has shown so far, built from its progress events.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunProgress {
    root: AgentTranscript,
    session: Option<String>,
    usage: Option<crate::session_graph::TokenUsage>,
    context: Option<crate::sessions::ContextUsage>,
}

impl RunProgress {
    pub fn apply(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::Session(id) => self.session = Some(id),
            AgentEvent::Usage(usage) => self.usage = Some(usage),
            AgentEvent::Context(context) => self.context = Some(context),
            event => self.root.apply(event),
        }
    }

    /// Stamps the calls that have no time yet with `now` (RFC 3339). The server calls it after each
    /// batch of events, so a call carries the time its batch arrived (#330). Core keeps no clock.
    pub fn stamp_new_tools(&mut self, now: &str) {
        for tool in self.root.tools.iter_mut().filter(|tool| tool.at.is_none()) {
            tool.at = Some(now.to_string());
        }
    }

    /// Stamps the calls that have settled (done or failed) and have no end yet with `now` (RFC 3339),
    /// the moment the server saw them finish. Observed, not provider-given (ADR-0085 point 3).
    pub fn stamp_settled_tools(&mut self, now: &str) {
        for tool in self
            .root
            .tools
            .iter_mut()
            .filter(|tool| tool.ended_at.is_none() && tool.status != ToolStatus::Running)
        {
            tool.ended_at = Some(now.to_string());
        }
    }

    /// The agent's own session id, once it has reported one.
    pub fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    /// The text so far, one entry per segment, the open segment last.
    pub fn messages(&self) -> Vec<String> {
        self.root.visible_messages()
    }

    pub fn tools(&self) -> &[ToolActivity] {
        &self.root.tools
    }

    /// Token usage the run reported, if its provider reports any outside telemetry.
    pub fn usage(&self) -> Option<&crate::session_graph::TokenUsage> {
        self.usage.as_ref()
    }

    /// The context the run reported last, if the provider reports it.
    pub fn context(&self) -> Option<crate::sessions::ContextUsage> {
        self.context
    }
}

impl AgentTranscript {
    fn apply(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::Text(fragment) => self.push_text(&fragment),
            AgentEvent::ToolStarted(mut tool) => {
                self.close_segment();
                if find_tool_mut(&mut self.tools, &tool.id).is_none() {
                    // Blank segments are not shown, so they do not count toward the position.
                    tool.position = self
                        .messages
                        .iter()
                        .filter(|message| !message.trim().is_empty())
                        .count();
                    self.tools.push(tool);
                }
            }
            AgentEvent::ToolFinished { id, status, output } => {
                if let Some(tool) = find_tool_mut(&mut self.tools, &id) {
                    tool.status = status;
                    tool.output = output;
                }
            }
            AgentEvent::Question { tool, question } => {
                // A question for a call that is not shown cannot be answered in the dock, so it is dropped.
                if let Some(call) = find_tool_mut(&mut self.tools, &tool) {
                    call.question = Some(question);
                }
            }
            // A session id belongs to the run, not to a transcript: `RunProgress` keeps it.
            AgentEvent::Session(_) | AgentEvent::Usage(_) | AgentEvent::Context(_) => {}
            AgentEvent::Nested { parent, event } => {
                match find_tool_mut(&mut self.tools, &parent) {
                    Some(tool) => tool
                        .run
                        .get_or_insert_with(AgentTranscript::default)
                        .apply(*event),
                    // A sub-agent whose call was never announced is shown with the conversation
                    // rather than dropped: its text is not lost, only its place is.
                    None => self.apply(*event),
                }
            }
        }
    }

    fn push_text(&mut self, fragment: &str) {
        match self.messages.last_mut() {
            Some(last) if self.open => last.push_str(fragment),
            _ => self.messages.push(fragment.to_string()),
        }
        self.open = true;
    }

    fn close_segment(&mut self) {
        if self.open {
            if let Some(last) = self.messages.last_mut() {
                let trimmed = last.trim_end().to_string();
                *last = trimmed;
            }
            self.open = false;
        }
    }

    fn visible_messages(&self) -> Vec<String> {
        self.messages
            .iter()
            .filter(|message| !message.trim().is_empty())
            .map(|message| message.trim_end().to_string())
            .collect()
    }
}

/// A tool call anywhere in the tree: a sub-agent's own calls live inside its parent's `run`.
fn find_tool_mut<'a>(tools: &'a mut [ToolActivity], id: &str) -> Option<&'a mut ToolActivity> {
    if let Some(index) = tools.iter().position(|tool| tool.id == id) {
        return Some(&mut tools[index]);
    }
    for tool in tools.iter_mut() {
        if let Some(run) = tool.run.as_mut()
            && let Some(found) = find_tool_mut(&mut run.tools, id)
        {
            return Some(found);
        }
    }
    None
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
            run: None,
            position: 0,
            question: None,
            at: None,
            ended_at: None,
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
    fn a_settled_call_is_stamped_with_its_end_once() {
        let mut progress = RunProgress::default();
        progress.apply(AgentEvent::ToolStarted(tool("t1")));
        progress.apply(AgentEvent::ToolStarted(tool("t2")));
        progress.apply(AgentEvent::ToolStarted(tool("t3")));
        progress.apply(AgentEvent::ToolFinished {
            id: "t1".into(),
            status: ToolStatus::Done,
            output: None,
        });
        progress.apply(AgentEvent::ToolFinished {
            id: "t3".into(),
            status: ToolStatus::Failed,
            output: None,
        });
        progress.stamp_settled_tools("2026-12-15T10:00:02Z");
        progress.stamp_settled_tools("2026-12-15T10:00:09Z");
        let ends: Vec<Option<&str>> = progress
            .tools()
            .iter()
            .map(|tool| tool.ended_at.as_deref())
            .collect();
        assert_eq!(
            ends,
            [
                Some("2026-12-15T10:00:02Z"),
                None,
                Some("2026-12-15T10:00:02Z")
            ],
            "a done and a failed call keep their first end; the running one has none"
        );
    }

    #[test]
    fn a_tool_records_how_many_text_segments_came_before_it() {
        let mut progress = RunProgress::default();
        progress.apply(AgentEvent::Text("First.".into()));
        progress.apply(AgentEvent::ToolStarted(tool("t1")));
        progress.apply(AgentEvent::ToolStarted(tool("t2")));
        progress.apply(AgentEvent::Text("Second.".into()));
        progress.apply(AgentEvent::ToolStarted(tool("t3")));
        progress.apply(AgentEvent::Text("   ".into()));
        progress.apply(AgentEvent::ToolStarted(tool("t4")));
        let positions: Vec<usize> = progress.tools().iter().map(|tool| tool.position).collect();
        // Two tools share the position after the first text; the blank segment does not count.
        assert_eq!(positions, [1, 1, 2, 2]);
    }

    #[test]
    fn a_question_is_attached_to_the_call_that_asked_it() {
        let mut progress = RunProgress::default();
        progress.apply(AgentEvent::ToolStarted(tool("q1")));
        let question = AgentQuestion {
            id: "frm_1".into(),
            items: vec![],
        };
        progress.apply(AgentEvent::Question {
            tool: "q1".into(),
            question: question.clone(),
        });
        // A question for a call that is not shown is dropped rather than shown without its call.
        progress.apply(AgentEvent::Question {
            tool: "ghost".into(),
            question: question.clone(),
        });
        assert_eq!(progress.tools()[0].question, Some(question));
        assert_eq!(progress.tools().len(), 1);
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

    #[test]
    fn a_sub_agent_keeps_its_own_text_and_tools_under_its_call() {
        let mut progress = RunProgress::default();
        progress.apply(AgentEvent::ToolStarted(tool("task")));
        progress.apply(AgentEvent::Nested {
            parent: "task".into(),
            event: Box::new(AgentEvent::Text("Searching.".into())),
        });
        progress.apply(AgentEvent::Nested {
            parent: "task".into(),
            event: Box::new(AgentEvent::ToolStarted(tool("inner"))),
        });
        // A sub-sub-agent is found through its parent, wherever that parent sits in the tree.
        progress.apply(AgentEvent::Nested {
            parent: "inner".into(),
            event: Box::new(AgentEvent::Text("Deeper.".into())),
        });
        let run = progress.tools()[0].run.clone().expect("sub-agent run");
        assert_eq!(run.messages, ["Searching."]);
        assert_eq!(
            run.tools[0].run.as_ref().expect("deeper run").messages,
            ["Deeper."]
        );
        // The conversation itself stays empty: the sub-agent's text is not shown twice.
        assert!(progress.messages().is_empty());
    }

    #[test]
    fn a_sub_agent_with_no_announced_call_is_shown_with_the_conversation() {
        let mut progress = RunProgress::default();
        progress.apply(AgentEvent::Nested {
            parent: "ghost".into(),
            event: Box::new(AgentEvent::Text("Lost place, kept text.".into())),
        });
        assert_eq!(progress.messages(), ["Lost place, kept text."]);
    }
}
