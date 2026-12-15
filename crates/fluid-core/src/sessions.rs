//! Agent sessions as the shell lists them. A session is recorded from one agent run; anything the
//! run did not report (model name, line counts) stays `None` instead of being guessed.

use serde::{Deserialize, Serialize};

use crate::{
    AgentResponse, AttachmentRef, ChatRunState, Cost, PatchProposal, PriceTable, RunStep,
    TokenUsage, ToolCounts, TrustMode, estimate_turn_cost, run_steps, tool_counts,
};

/// Opens the message of a turn a failed run settled with, so a chat's status can tell it apart.
pub const RUN_FAILED_PREFIX: &str = "The run failed: ";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatTurn {
    pub prompt: String,
    pub agent_session: String,
    pub messages: Vec<String>,
    pub patches: Vec<PatchProposal>,
    pub narrative: Option<String>,
    pub created_at: String,
    /// True while the background run that fills this turn has not settled yet (Start work).
    #[serde(default)]
    pub pending: bool,
    /// Tool calls the agent made during the run, in the order they started. Filled while the run is
    /// still going, so the transcript can show what the agent did before the answer arrives.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ToolActivity>,
    /// External files the message referred to (ADR-0049), with the status the run saw, so the chat
    /// shows each chip again after a reload. Only references are kept, never the file's content.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<AttachmentRef>,
    /// Context the agent reported for this run: tokens in context and the window size. Absent when the
    /// agent reports none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<ContextUsage>,
    /// The model requested for the run (the chat's choice, else the provider's saved one; possibly an
    /// alias such as `sonnet`, not an id the provider confirmed). Absent when
    /// the provider ran on its own default, or for a turn stored before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Tokens the settled run used, as the agent's final result reported them (#369). Absent when
    /// the agent reports none, while the run is pending, and for a turn stored before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
    /// RFC 3339 time the run started (whole seconds). Absent for a turn stored before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    /// RFC 3339 time the run ended (whole seconds), before any follow-up work; failed runs included. Absent while pending and for old turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    /// Additive cost estimate of this settled turn from the active price table (#376). Absent when
    /// the turn is pending, has no usage or model, or the model has no price. Never stored: the
    /// server recomputes it when serving a conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<Cost>,
}

/// How full the agent's context is: `used` tokens out of a window of `size` tokens.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContextUsage {
    pub used: u64,
    pub size: u64,
}

/// Maximum characters kept from a tool's input or output: the transcript shows a preview, not a dump.
pub const TOOL_PREVIEW_CHARS: usize = 2_000;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ToolStatus {
    Running,
    Done,
    Failed,
}

/// One tool call reported by an agent CLI. `summary` is a short preview of its input (a command, a
/// path); `output` is a preview of its result once it has one.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolActivity {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    pub status: ToolStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// What a sub-agent did, when this tool is one (Claude's Task tool). Its own text and tool
    /// calls, in the order they happened, so the transcript can open the sub-agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<AgentTranscript>,
    /// How many text segments came before this call in its transcript. The call is shown right after
    /// them, so the transcript keeps the order the agent worked in. 0 for records that predate it.
    #[serde(default)]
    pub position: usize,
    /// The question this call asks the user, while the run waits for the answer (ADR-0044).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<AgentQuestion>,
    /// RFC 3339 time the call was first seen, stamped by the server as the run streams (#330). Absent
    /// for a call stored before it was recorded, and for a sub-agent's calls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// RFC 3339 time the call ended, stored only when the provider reports one (#398). The server
    /// never infers it, so it is absent for every call today and the span keeps a zero duration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
}

/// A question an agent asks the user during a run (opencode's `question` tool). The dock shows it
/// under its call; the answer goes back to the run through `QuestionAnswer` (ADR-0044).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentQuestion {
    /// Identifies the question an answer belongs to.
    pub id: String,
    pub items: Vec<AgentQuestionItem>,
}

/// One question inside an `AgentQuestion`, answered under `key`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentQuestionItem {
    pub key: String,
    #[serde(default)]
    pub header: String,
    pub question: String,
    #[serde(default)]
    pub options: Vec<AgentQuestionOption>,
    /// True when several options may be chosen; the answer is then a list.
    #[serde(default)]
    pub multiple: bool,
    /// True when the user may type an answer that is not one of the options.
    #[serde(default)]
    pub custom: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentQuestionOption {
    pub value: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
}

/// The text and tool calls of one agent run: the conversation itself, or a sub-agent inside it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentTranscript {
    #[serde(default)]
    pub messages: Vec<String>,
    #[serde(default)]
    pub tools: Vec<ToolActivity>,
    /// True while the last message is still being written. It only exists while the run streams, so
    /// it is not stored.
    #[serde(skip)]
    pub open: bool,
}

impl ToolActivity {
    /// Clips a preview to `TOOL_PREVIEW_CHARS`, marking the cut so a reader knows output was dropped.
    pub fn preview(text: &str) -> String {
        if text.chars().count() <= TOOL_PREVIEW_CHARS {
            return text.to_string();
        }
        let head: String = text.chars().take(TOOL_PREVIEW_CHARS).collect();
        format!("{head}…")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatSession {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub task_key: String,
    pub agent: String,
    pub trust: TrustMode,
    pub turns: Vec<ChatTurn>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatSessionSummary {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    pub task_key: String,
    pub agent: String,
    pub turn_count: usize,
    /// True while the last turn of this conversation is still being written. List views read this
    /// flag instead of loading every session, so no per-card request is needed.
    pub running: bool,
    /// Where the agent run stands (running, waiting for an answer, failed, idle). The Board card
    /// shows it as a pill, so the client never inspects turns or tool calls itself (#207).
    #[serde(default)]
    pub run_state: ChatRunState,
    /// The end of the last message of the last turn (at most `TAIL_CHARS` characters), so a running
    /// row can show what the agent is writing without loading the conversation. Empty when none.
    #[serde(default)]
    pub last_message_tail: String,
    /// When the last turn started; the client measures the run from here. Absent with no turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run_started_at: Option<String>,
    /// The model the last run asked for; absent when unknown (#330).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run_model: Option<String>,
    /// Tool-call counters of the last run, for the Board card (#330).
    #[serde(default)]
    pub last_run_tools: ToolCounts,
    /// The last few tool calls of the last run, newest last (#330).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_run_steps: Vec<RunStep>,
}

/// How many trailing characters of the last message a list row carries.
pub const TAIL_CHARS: usize = 160;

impl ChatSession {
    pub fn summary(&self) -> ChatSessionSummary {
        let last = self.turns.last();
        ChatSessionSummary {
            id: self.id.clone(),
            title: self.title.clone(),
            updated_at: self.updated_at.clone(),
            task_key: self.task_key.clone(),
            agent: self.agent.clone(),
            turn_count: self.turns.len(),
            running: last.is_some_and(|turn| turn.pending),
            run_state: ChatRunState::of(self),
            last_message_tail: last.map(|turn| tail_of(&turn.messages)).unwrap_or_default(),
            last_run_started_at: last.map(|turn| turn.created_at.clone()),
            last_run_model: last.and_then(|turn| turn.model.clone()),
            last_run_tools: last
                .map(|turn| tool_counts(&turn.tools))
                .unwrap_or_default(),
            last_run_steps: last.map(run_steps).unwrap_or_default(),
        }
    }

    /// A copy whose settled turns carry an additive estimate from `table` (#376). The stored
    /// transcript is untouched: the price table can change without rewriting history.
    pub fn with_costs(&self, table: &PriceTable) -> Self {
        let mut priced = self.clone();
        for turn in &mut priced.turns {
            if !turn.pending {
                turn.cost = estimate_turn_cost(turn.model.as_deref(), turn.usage.as_ref(), table);
            }
        }
        priced
    }
}

/// The last `TAIL_CHARS` characters of the most recent message, counted in characters so no
/// multi-byte character is cut.
fn tail_of(messages: &[String]) -> String {
    let Some(text) = messages.last() else {
        return String::new();
    };
    let total = text.chars().count();
    text.chars()
        .skip(total.saturating_sub(TAIL_CHARS))
        .collect()
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SessionStatus {
    Review,
    Applied,
    Watching,
    Idle,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentSession {
    pub id: String,
    pub provider: String,
    pub model: Option<String>,
    pub title: String,
    pub status: SessionStatus,
    pub files: usize,
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
    pub note: String,
}

/// Builds the listed session for one run. A run with patches waits for review; otherwise it is idle.
pub fn session_from_run(provider: &str, prompt: &str, response: &AgentResponse) -> AgentSession {
    let mut paths: Vec<&str> = response
        .patches
        .iter()
        .flat_map(|patch| patch.files.iter().map(|file| file.path.as_str()))
        .collect();
    paths.sort_unstable();
    paths.dedup();
    let status = if paths.is_empty() {
        SessionStatus::Idle
    } else {
        SessionStatus::Review
    };
    let note = response
        .narrative
        .clone()
        .or_else(|| response.messages.first().cloned())
        .unwrap_or_default();
    AgentSession {
        id: response.session.clone(),
        provider: provider.to_string(),
        model: None,
        title: prompt.lines().next().unwrap_or_default().trim().to_string(),
        status,
        files: paths.len(),
        additions: None,
        deletions: None,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StepKind;
    use crate::{FilePatch, PatchProposal};

    fn response(paths: &[&str]) -> AgentResponse {
        AgentResponse {
            agent: "fake".into(),
            session: "s-1".into(),
            patches: vec![PatchProposal {
                id: String::new(),
                task_key: "local:1".into(),
                files: paths
                    .iter()
                    .map(|path| FilePatch {
                        path: (*path).into(),
                        hunks: Vec::new(),
                        after: None,
                        repo: None,
                    })
                    .collect(),
                summary: String::new(),
            }],
            messages: vec!["first message".into()],
            narrative: None,
        }
    }

    #[test]
    fn a_run_with_patches_waits_for_review_and_counts_distinct_files() {
        let session = session_from_run(
            "claude-code",
            "Add tag orphan detection\nmore",
            &response(&["a.rs", "a.rs", "b.rs"]),
        );
        assert_eq!(session.status, SessionStatus::Review);
        assert_eq!(session.files, 2);
        assert_eq!(session.title, "Add tag orphan detection");
        assert_eq!(session.note, "first message");
        assert_eq!(session.additions, None);
    }

    #[test]
    fn a_run_without_patches_is_idle() {
        let session = session_from_run("opencode", "Explain", &response(&[]));
        assert_eq!(session.status, SessionStatus::Idle);
        assert_eq!(session.files, 0);
    }

    fn session_with_turns(turns: Vec<ChatTurn>) -> ChatSession {
        ChatSession {
            id: "chat-summary".into(),
            title: "Summary".into(),
            created_at: "2026-12-01T10:00:00Z".into(),
            updated_at: "2026-12-01T10:01:00Z".into(),
            task_key: "local:155".into(),
            agent: "fluid".into(),
            trust: TrustMode::Task,
            turns,
        }
    }

    fn turn(pending: bool) -> ChatTurn {
        ChatTurn {
            prompt: "Write the patch".into(),
            agent_session: String::new(),
            messages: Vec::new(),
            patches: Vec::new(),
            narrative: None,
            created_at: "2026-12-01T10:01:00Z".into(),
            pending,
            tools: Vec::new(),
            attachments: Vec::new(),
            context: None,
            model: None,
            usage: None,
            started_at: None,
            ended_at: None,
            cost: None,
        }
    }

    #[test]
    fn a_summary_is_running_only_when_the_last_turn_is_pending() {
        assert!(
            session_with_turns(vec![turn(false), turn(true)])
                .summary()
                .running
        );
        assert!(
            !session_with_turns(vec![turn(true), turn(false)])
                .summary()
                .running
        );
        assert!(!session_with_turns(Vec::new()).summary().running);
    }

    #[test]
    fn a_summary_carries_the_end_of_the_last_message_and_the_run_start() {
        let mut long = turn(true);
        long.messages = vec!["old".into(), format!("{}é-end", "x".repeat(300))];
        let summary = session_with_turns(vec![turn(false), long]).summary();
        assert_eq!(summary.last_message_tail.chars().count(), TAIL_CHARS);
        assert!(summary.last_message_tail.ends_with("é-end"));
        assert_eq!(
            summary.last_run_started_at.as_deref(),
            Some("2026-12-01T10:01:00Z")
        );
    }

    #[test]
    fn a_summary_with_no_turn_has_no_tail_and_no_start() {
        let summary = session_with_turns(Vec::new()).summary();
        assert!(summary.last_message_tail.is_empty());
        assert_eq!(summary.last_run_started_at, None);
    }

    #[test]
    fn shared_summary_fixture_matches_the_rust_contract() {
        let fixture = include_str!("../../../fixtures/contracts/chat-session-summaries.json");
        let summaries: Vec<ChatSessionSummary> = serde_json::from_str(fixture).expect("summaries");
        assert_eq!(summaries.iter().filter(|item| item.running).count(), 2);
        assert_eq!(
            summaries
                .iter()
                .find(|item| item.running)
                .map(|item| item.id.as_str()),
            Some("chat-running")
        );
        let card = &summaries[0];
        assert_eq!(card.last_run_model.as_deref(), Some("claude-sonnet-4-5"));
        assert_eq!(card.last_run_tools.total, 6);
        assert_eq!(card.last_run_steps.len(), 5);
        assert_eq!(card.last_run_steps[2].kind, StepKind::Edit);
        assert!(summaries[1].last_run_steps.is_empty());
        let states: Vec<ChatRunState> = summaries.iter().map(|item| item.run_state).collect();
        assert_eq!(
            states,
            [
                ChatRunState::Running,
                ChatRunState::Waiting,
                ChatRunState::Failed,
                ChatRunState::Idle,
                ChatRunState::Idle
            ]
        );
    }

    #[test]
    fn shared_chat_fixture_matches_the_rust_contract() {
        let fixture = include_str!("../../../fixtures/contracts/chat-sessions.json");
        let sessions: Vec<ChatSession> = serde_json::from_str(fixture).expect("chat sessions");
        assert_eq!(sessions[0].turns[0].prompt, "Review the parser changes");
        assert_eq!(sessions[0].trust, TrustMode::Task);
        let question = sessions[0].turns[0]
            .tools
            .iter()
            .find_map(|tool| tool.question.as_ref())
            .expect("a question on a tool call");
        assert_eq!(question.id, "frm_push");
        assert_eq!(question.items[0].options[0].label, "Yes");
        let turn = &sessions[0].turns[0];
        assert_eq!(turn.model.as_deref(), Some("claude-sonnet-5-5"));
        assert_eq!(turn.usage.as_ref().map(|usage| usage.cache_read), Some(800));
        assert_eq!(turn.ended_at.as_deref(), Some("2026-11-25T10:05:00Z"));
        assert_eq!(
            turn.tools[0].ended_at.as_deref(),
            Some("2026-11-25T10:02:09Z")
        );
        assert_eq!(turn.tools[1].ended_at, None);

        let before = serde_json::to_value(&sessions[0]).expect("json");
        let priced = sessions[0].with_costs(&PriceTable::builtin());
        let cost = priced.turns[0].cost.as_ref().expect("an estimated turn");
        assert_eq!(cost.currency, "USD");
        assert!((cost.amount - 0.00894).abs() < 1e-9);
        assert_eq!(serde_json::to_value(&sessions[0]).expect("json"), before);
    }
}
