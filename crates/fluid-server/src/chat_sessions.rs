use std::{
    fmt, fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use fluid_core::{
    AgentRequest, AgentResponse, BackToNow, ChatSession, ChatSessionSummary, ChatTurn,
    RUN_FAILED_PREFIX, ToolActivity,
};

/// The text segments written before the last tool call of a run. They stay in the settled turn, so
/// each tool call keeps its place among them; the text after that call is the answer, which the
/// response replaces.
fn narration_before_tools(messages: &[String], tools: &[ToolActivity]) -> Vec<String> {
    let last = tools.iter().map(|tool| tool.position).max().unwrap_or(0);
    messages.iter().take(last).cloned().collect()
}

#[derive(Debug)]
pub(crate) enum ChatSessionError {
    InvalidId,
    NotFound(String),
    NotOnNow(String),
    Io(String),
    Json(String),
}

impl fmt::Display for ChatSessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId => write!(formatter, "invalid conversation id"),
            Self::NotFound(id) => write!(formatter, "conversation `{id}` not found"),
            Self::NotOnNow(id) => write!(formatter, "conversation `{id}` is not on Now"),
            Self::Io(message) => write!(formatter, "conversation storage error: {message}"),
            Self::Json(message) => write!(formatter, "invalid conversation file: {message}"),
        }
    }
}

#[derive(Debug)]
pub(crate) struct ChatSessionStore {
    root: PathBuf,
}

impl ChatSessionStore {
    pub(crate) fn new(workspace_root: &Path) -> Self {
        Self {
            root: workspace_root.join(".fluid-coding/sessions"),
        }
    }

    pub(crate) fn list(&self) -> Result<Vec<ChatSessionSummary>, ChatSessionError> {
        Ok(self.read_all()?.iter().map(ChatSession::summary).collect())
    }

    /// Every session, newest first, for callers that derive their own view of them.
    pub(crate) fn sessions(&self) -> Result<Vec<ChatSession>, ChatSessionError> {
        self.read_all()
    }

    /// The most recently updated session, parsed in the same single pass over the files as `list`.
    pub(crate) fn latest(&self) -> Result<Option<ChatSession>, ChatSessionError> {
        Ok(self.read_all()?.into_iter().next())
    }

    /// True when any stored conversation has a turn still pending. Used by the autowork queue to
    /// avoid starting a new task while a non-CLI/background run is in flight.
    pub(crate) fn has_pending_turn(&self) -> Result<bool, ChatSessionError> {
        Ok(self
            .read_all()?
            .into_iter()
            .any(|session| session.turns.iter().any(|turn| turn.pending)))
    }

    /// Every session, newest `updated_at` first; each file is read and parsed once.
    fn read_all(&self) -> Result<Vec<ChatSession>, ChatSessionError> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        let mut sessions = Vec::new();
        for entry in fs::read_dir(&self.root).map_err(io_error)? {
            let path = entry.map_err(io_error)?.path();
            if path.extension().and_then(|value| value.to_str()) != Some("json") {
                continue;
            }
            sessions.push(self.read_path(&path)?);
        }
        sessions.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
        Ok(sessions)
    }

    pub(crate) fn get(&self, id: &str) -> Result<ChatSession, ChatSessionError> {
        self.read_path(&self.path(id)?)
    }

    /// The finished turns of a conversation as text for the next run; `None` when it has none yet.
    pub(crate) fn history(&self, id: &str) -> Option<String> {
        crate::chat_history::render_history(&self.get(id).ok()?.turns)
    }

    /// Writes a conversation whose run has not finished yet, so Start work can open it at once. The
    /// turn stays `pending` until `record` settles it with the response, or `fail` with an error.
    pub(crate) fn start_run(
        &self,
        id: &str,
        provider: &str,
        request: &AgentRequest,
        now: &str,
    ) -> Result<ChatSession, ChatSessionError> {
        self.start_run_with_title(id, provider, request, &request.prompt, now, None)
    }

    /// A caller that already knows the user's words (task intake) can name the conversation after
    /// them, and store them as the turn's prompt. `request.prompt` may carry instructions and the
    /// transcript for the agent; those must not be shown back to the user as their own message.
    pub(crate) fn start_run_with_title(
        &self,
        id: &str,
        provider: &str,
        request: &AgentRequest,
        shown_prompt: &str,
        now: &str,
        title: Option<&str>,
    ) -> Result<ChatSession, ChatSessionError> {
        let path = self.path(id)?;
        let turn = ChatTurn {
            prompt: shown_prompt.to_string(),
            agent_session: String::new(),
            messages: Vec::new(),
            patches: Vec::new(),
            narrative: None,
            created_at: now.to_string(),
            pending: true,
            tools: Vec::new(),
            attachments: request.attachments.clone(),
            context: None,
        };
        // A follow-up message continues the stored conversation: its earlier turns stay on disk.
        let session = if path.exists() {
            let mut session = self.read_path(&path)?;
            session.updated_at = now.to_string();
            session.task_key = request.task_key.clone();
            session.agent = provider.to_string();
            session.trust = request.trust;
            session.turns.push(turn);
            session
        } else {
            ChatSession {
                id: id.to_string(),
                title: title
                    .map(short_title)
                    .unwrap_or_else(|| title_from_prompt(shown_prompt)),
                created_at: now.to_string(),
                updated_at: now.to_string(),
                task_key: request.task_key.clone(),
                agent: provider.to_string(),
                trust: request.trust,
                back_to_now: None,
                turns: vec![turn],
            }
        };
        self.write(&session)?;
        Ok(session)
    }

    /// Writes what a running turn has produced so far. Only a pending turn is changed: a settled turn
    /// stays as it was recorded.
    pub(crate) fn update_pending(
        &self,
        id: &str,
        messages: Vec<String>,
        tools: Vec<fluid_core::ToolActivity>,
        context: Option<fluid_core::ContextUsage>,
    ) -> Result<(), ChatSessionError> {
        let path = self.path(id)?;
        let mut session = self.read_path(&path)?;
        if let Some(turn) = session.turns.last_mut().filter(|turn| turn.pending) {
            turn.messages = messages;
            turn.tools = tools;
            turn.context = context.or(turn.context);
            self.write(&session)?;
        }
        Ok(())
    }

    /// Records the agent's own session id on the pending turn as soon as the agent reports it, so
    /// session analysis can match the run's traces while it is still going.
    pub(crate) fn set_pending_session(
        &self,
        id: &str,
        agent_session: &str,
    ) -> Result<(), ChatSessionError> {
        let path = self.path(id)?;
        let mut session = self.read_path(&path)?;
        if let Some(turn) = session.turns.last_mut().filter(|turn| turn.pending) {
            if turn.agent_session != agent_session {
                turn.agent_session = agent_session.to_string();
                self.write(&session)?;
            }
        }
        Ok(())
    }

    /// Settles every pending turn left on disk by a previous server process. Called once at startup,
    /// before any run exists, so a turn still pending then was interrupted. Returns how many turns
    /// were settled.
    pub(crate) fn settle_interrupted(&self, now: &str) -> Result<usize, ChatSessionError> {
        let mut settled = 0;
        for mut session in self.read_all()? {
            let mut changed = false;
            for turn in session.turns.iter_mut().filter(|turn| turn.pending) {
                turn.pending = false;
                turn.messages = vec![format!(
                    "{RUN_FAILED_PREFIX}The app stopped before this run finished."
                )];
                settled += 1;
                changed = true;
            }
            if changed {
                session.updated_at = now.to_string();
                self.write(&session)?;
            }
        }
        Ok(settled)
    }

    /// Settles the pending turn of a background run with its error, so the transcript never stays
    /// pending after the run failed.
    pub(crate) fn fail(&self, id: &str, error: &str, now: &str) -> Result<(), ChatSessionError> {
        let mut session = self.get(id)?;
        if let Some(turn) = session.turns.last_mut().filter(|turn| turn.pending) {
            turn.pending = false;
            turn.messages = vec![format!("{RUN_FAILED_PREFIX}{error}")];
        }
        session.updated_at = now.to_string();
        self.write(&session)
    }

    pub(crate) fn record(
        &self,
        id: &str,
        provider: &str,
        request: &AgentRequest,
        response: &AgentResponse,
        now: &str,
    ) -> Result<ChatSession, ChatSessionError> {
        let path = self.path(id)?;
        // The text and tool calls a background run reported while it ran belong to the turn that settles
        // now. The text written before the last tool call stays, so the calls keep their place in it.
        // The turn keeps the prompt it was started with, so the user's words stay the shown prompt.
        let (narration, tools, reported_session, shown_prompt, context) = if path.exists() {
            self.read_path(&path)?
                .turns
                .last()
                .filter(|turn| turn.pending)
                .map(|turn| {
                    (
                        turn.messages.clone(),
                        turn.tools.clone(),
                        turn.agent_session.clone(),
                        Some(turn.prompt.clone()),
                        turn.context,
                    )
                })
                .unwrap_or_default()
        } else {
            (Vec::new(), Vec::new(), String::new(), None, None)
        };
        let messages = narration_before_tools(&narration, &tools)
            .into_iter()
            .chain(response.messages.iter().cloned())
            .collect();
        let turn = ChatTurn {
            prompt: shown_prompt.unwrap_or_else(|| request.prompt.clone()),
            // The id the agent reported while running is the one its traces carry; keep it.
            agent_session: if reported_session.is_empty() {
                response.session.clone()
            } else {
                reported_session
            },
            messages,
            patches: response.patches.clone(),
            narrative: response.narrative.clone(),
            created_at: now.to_string(),
            pending: false,
            tools,
            attachments: request.attachments.clone(),
            context,
        };
        let mut session = if path.exists() {
            self.read_path(&path)?
        } else {
            ChatSession {
                id: id.to_string(),
                title: title_from_prompt(&request.prompt),
                created_at: now.to_string(),
                updated_at: now.to_string(),
                task_key: request.task_key.clone(),
                agent: provider.to_string(),
                trust: request.trust,
                back_to_now: None,
                turns: Vec::new(),
            }
        };
        session.updated_at = now.to_string();
        session.task_key = request.task_key.clone();
        session.agent = provider.to_string();
        session.trust = request.trust;
        match session.turns.last_mut().filter(|turn| turn.pending) {
            Some(pending) => *pending = turn,
            None => session.turns.push(turn),
        }
        self.write(&session)?;
        Ok(session)
    }

    pub(crate) fn rename(&self, id: &str, title: &str) -> Result<ChatSession, ChatSessionError> {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(ChatSessionError::Json("title must not be empty".into()));
        }
        let mut session = self.get(id)?;
        session.title = trimmed.chars().take(120).collect();
        self.write(&session)?;
        Ok(session)
    }

    /// Sends a conversation back to Now. Parking a chat again shows its card again.
    pub(crate) fn park_on_now(&self, id: &str, now: &str) -> Result<ChatSession, ChatSessionError> {
        let mut session = self.get(id)?;
        session.back_to_now = Some(BackToNow {
            parked_at: now.to_string(),
            archived: false,
        });
        self.write(&session)?;
        Ok(session)
    }

    /// Hides a Now card. The conversation itself stays stored and reachable from its task.
    pub(crate) fn archive_now_card(&self, id: &str) -> Result<ChatSession, ChatSessionError> {
        let mut session = self.get(id)?;
        let flag = session
            .back_to_now
            .as_mut()
            .ok_or_else(|| ChatSessionError::NotOnNow(id.to_string()))?;
        flag.archived = true;
        self.write(&session)?;
        Ok(session)
    }

    pub(crate) fn delete(&self, id: &str) -> Result<(), ChatSessionError> {
        let path = self.path(id)?;
        if !path.exists() {
            return Err(ChatSessionError::NotFound(id.to_string()));
        }
        fs::remove_file(path).map_err(io_error)
    }

    /// Removes every stored conversation file and returns how many were removed.
    pub(crate) fn clear(&self) -> Result<usize, ChatSessionError> {
        if !self.root.exists() {
            return Ok(0);
        }
        let mut removed = 0;
        for entry in fs::read_dir(&self.root).map_err(io_error)? {
            let path = entry.map_err(io_error)?.path();
            if path.extension().and_then(|value| value.to_str()) == Some("json") {
                fs::remove_file(path).map_err(io_error)?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    fn path(&self, id: &str) -> Result<PathBuf, ChatSessionError> {
        if id.is_empty()
            || id.len() > 80
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err(ChatSessionError::InvalidId);
        }
        Ok(self.root.join(format!("{id}.json")))
    }

    /// Reads one stored conversation. A legacy trust (`propose`, `edit`) becomes `task` with a
    /// warning, so one old file cannot make every conversation list fail (see ADR-0058, decision 6).
    fn read_path(&self, path: &Path) -> Result<ChatSession, ChatSessionError> {
        let text = fs::read_to_string(path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                ChatSessionError::NotFound(
                    path.file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into(),
                )
            } else {
                io_error(error)
            }
        })?;
        let mut raw: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| ChatSessionError::Json(error.to_string()))?;
        if let Some(slot) = raw.get_mut("trust") {
            crate::projects::trust_repair::repair(slot, path, "trust");
        }
        serde_json::from_value(raw).map_err(|error| ChatSessionError::Json(error.to_string()))
    }

    fn write(&self, session: &ChatSession) -> Result<(), ChatSessionError> {
        fs::create_dir_all(&self.root).map_err(io_error)?;
        let path = self.path(&session.id)?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp = self.root.join(format!(
            ".{}.{}.{nanos}.tmp",
            session.id,
            std::process::id()
        ));
        let encoded = serde_json::to_string_pretty(session)
            .map_err(|error| ChatSessionError::Json(error.to_string()))?;
        fs::write(&temp, encoded).map_err(io_error)?;
        fs::rename(&temp, path).map_err(|error| {
            let _ = fs::remove_file(&temp);
            io_error(error)
        })
    }
}

fn title_from_prompt(prompt: &str) -> String {
    short_title(prompt.lines().next().unwrap_or_default())
}

fn short_title(text: &str) -> String {
    let title: String = text.trim().chars().take(80).collect();
    if title.is_empty() {
        "New conversation".into()
    } else {
        title
    }
}

fn io_error(error: std::io::Error) -> ChatSessionError {
    ChatSessionError::Io(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::{AgentRequest, AgentResponse, TrustMode};

    fn workspace() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("fluid-chat-{nanos}-{}", std::process::id()))
    }

    fn request(prompt: &str) -> AgentRequest {
        AgentRequest {
            model: None,
            attachments: Vec::new(),
            team: None,
            conversation_id: Some("chat-1".into()),
            task_key: "local:1".into(),
            prompt: prompt.into(),
            trust: TrustMode::Task,
            files: Vec::new(),
            brief: None,
        }
    }

    fn response() -> AgentResponse {
        AgentResponse {
            agent: "fake".into(),
            session: "agent-1".into(),
            patches: Vec::new(),
            messages: vec!["done".into()],
            narrative: None,
        }
    }

    #[test]
    fn records_reopens_renames_and_deletes_a_conversation() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        store
            .record(
                "chat-1",
                "fake",
                &request("First prompt"),
                &response(),
                "2026-01-01T00:00:00Z",
            )
            .expect("record");
        store
            .record(
                "chat-1",
                "fake",
                &request("Follow up"),
                &response(),
                "2026-01-01T00:01:00Z",
            )
            .expect("append");
        assert_eq!(store.get("chat-1").expect("get").turns.len(), 2);
        assert_eq!(store.list().expect("list")[0].turn_count, 2);
        assert_eq!(
            store.rename("chat-1", "Parser work").expect("rename").title,
            "Parser work"
        );
        store.delete("chat-1").expect("delete");
        assert!(matches!(
            store.get("chat-1"),
            Err(ChatSessionError::NotFound(_))
        ));
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn a_second_message_sees_the_finished_turns_before_it() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        assert_eq!(store.history("chat-4"), None);
        store
            .start_run(
                "chat-4",
                "fluid",
                &request("What is the plan?"),
                "2026-01-01T00:00:00Z",
            )
            .expect("start");
        store
            .record(
                "chat-4",
                "fluid",
                &request("What is the plan?"),
                &response(),
                "2026-01-01T00:00:01Z",
            )
            .expect("record");
        let history = store.history("chat-4").expect("history");
        assert!(history.contains("User: What is the plan?"), "{history}");
        assert!(history.contains("Assistant: "), "{history}");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn a_shown_prompt_survives_the_run_and_its_settlement() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        store
            .start_run_with_title(
                "chat-3",
                "fluid",
                &request("Full prompt with the transcript"),
                "Add CSV export",
                "2026-01-01T00:00:00Z",
                Some("Add CSV export"),
            )
            .expect("start");
        assert_eq!(
            store.get("chat-3").expect("get").turns[0].prompt,
            "Add CSV export"
        );
        store
            .record(
                "chat-3",
                "fluid",
                &request("Full prompt with the transcript"),
                &response(),
                "2026-01-01T00:00:01Z",
            )
            .expect("record");
        let settled = store.get("chat-3").expect("get");
        assert_eq!(settled.turns.len(), 1);
        assert_eq!(settled.turns[0].prompt, "Add CSV export");
        assert_eq!(settled.title, "Add CSV export");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn settle_interrupted_clears_every_orphaned_pending_turn() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        store
            .start_run(
                "chat-9",
                "fluid",
                &request("Finish the work"),
                "2026-11-30T10:50:00Z",
            )
            .expect("start");
        assert!(store.has_pending_turn().expect("pending"));
        let settled = store
            .settle_interrupted("2026-12-01T10:00:00Z")
            .expect("settle");
        assert_eq!(settled, 1);
        assert!(!store.has_pending_turn().expect("pending"));
        let turn = &store.get("chat-9").expect("get").turns[0];
        assert!(!turn.pending);
        assert!(turn.messages[0].starts_with(RUN_FAILED_PREFIX));
        assert_eq!(
            store
                .settle_interrupted("2026-12-01T10:01:00Z")
                .expect("again"),
            0
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn a_pending_run_is_settled_in_place_or_failed() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        store
            .start_run(
                "chat-2",
                "fluid",
                &request("Implement task"),
                "2026-01-01T00:00:00Z",
            )
            .expect("start");
        assert!(store.get("chat-2").expect("get").turns[0].pending);
        store
            .record(
                "chat-2",
                "fake",
                &request("Implement task"),
                &response(),
                "2026-01-01T00:01:00Z",
            )
            .expect("settle");

        let settled = store.get("chat-2").expect("get");
        assert_eq!(settled.turns.len(), 1);
        assert!(!settled.turns[0].pending);
        assert_eq!(settled.turns[0].agent_session, "agent-1");

        store
            .start_run(
                "chat-3",
                "fluid",
                &request("Implement task"),
                "2026-01-01T00:02:00Z",
            )
            .expect("start");
        store
            .fail("chat-3", "no provider", "2026-01-01T00:03:00Z")
            .expect("fail");
        let failed = store.get("chat-3").expect("get");
        assert!(!failed.turns[0].pending);
        assert_eq!(failed.turns[0].messages, ["The run failed: no provider"]);
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn clears_every_stored_conversation() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        store
            .record(
                "chat-1",
                "fake",
                &request("One"),
                &response(),
                "2026-01-01T00:00:00Z",
            )
            .expect("record");
        store
            .record(
                "chat-2",
                "fake",
                &request("Two"),
                &response(),
                "2026-01-01T00:01:00Z",
            )
            .expect("record");
        assert_eq!(store.clear().expect("clear"), 2);
        assert!(store.list().expect("list").is_empty());
        assert_eq!(store.clear().expect("clear again"), 0);
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn latest_is_the_most_recently_updated_session() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        assert!(store.latest().expect("empty").is_none());
        for (id, at) in [
            ("chat-a", "2026-01-01T00:02:00Z"),
            ("chat-b", "2026-01-01T00:01:00Z"),
        ] {
            store
                .record(id, "fake", &request("Prompt"), &response(), at)
                .expect("record");
        }
        assert_eq!(
            store.latest().expect("latest").map(|s| s.id).as_deref(),
            Some("chat-a")
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn a_follow_up_run_keeps_the_earlier_turns() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        store
            .record(
                "chat-follow",
                "fake",
                &request("First prompt"),
                &response(),
                "2026-01-01T00:00:00Z",
            )
            .expect("record");
        store
            .start_run(
                "chat-follow",
                "fake",
                &request("Follow up"),
                "2026-01-01T00:01:00Z",
            )
            .expect("start follow-up");
        let running = store.get("chat-follow").expect("get");
        assert_eq!(running.turns.len(), 2);
        assert_eq!(running.turns[0].prompt, "First prompt");
        assert!(!running.turns[0].pending);
        assert!(running.turns[1].pending);
        store
            .record(
                "chat-follow",
                "fake",
                &request("Follow up"),
                &response(),
                "2026-01-01T00:02:00Z",
            )
            .expect("settle follow-up");
        let settled = store.get("chat-follow").expect("get");
        assert_eq!(settled.turns.len(), 2);
        assert_eq!(settled.turns[0].prompt, "First prompt");
        assert!(!settled.turns[1].pending);
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn a_settled_run_keeps_the_text_before_its_last_tool_call() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        store
            .start_run(
                "chat-4",
                "fluid",
                &request("Implement"),
                "2026-01-01T00:00:00Z",
            )
            .expect("start");
        let tool = |id: &str, position: usize| ToolActivity {
            id: id.into(),
            name: "Read".into(),
            summary: String::new(),
            status: fluid_core::ToolStatus::Done,
            output: None,
            run: None,
            position,
            question: None,
        };
        store
            .update_pending(
                "chat-4",
                vec![
                    "Reading the parser.".into(),
                    "Now the tests.".into(),
                    "Draft answer".into(),
                ],
                vec![tool("t1", 1), tool("t2", 2)],
                Some(fluid_core::ContextUsage {
                    used: 1200,
                    size: 200_000,
                }),
            )
            .expect("progress");
        store
            .record(
                "chat-4",
                "fluid",
                &request("Implement"),
                &response(),
                "2026-01-01T00:01:00Z",
            )
            .expect("settle");
        assert_eq!(
            store.get("chat-4").expect("get").turns[0].context,
            Some(fluid_core::ContextUsage {
                used: 1200,
                size: 200_000
            })
        );
        let settled = &store.get("chat-4").expect("get").turns[0];
        // The narration before the last call stays; the streamed answer is replaced by the response.
        assert_eq!(
            settled.messages,
            ["Reading the parser.", "Now the tests.", "done"]
        );
        assert_eq!(
            settled
                .tools
                .iter()
                .map(|tool| tool.position)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn a_stored_session_with_a_legacy_trust_loads_at_task_and_does_not_hide_the_others() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        store
            .record(
                "chat-1",
                "fake",
                &request("p"),
                &response(),
                "2026-01-01T00:00:00Z",
            )
            .expect("record");
        store
            .record(
                "chat-2",
                "fake",
                &request("q"),
                &response(),
                "2026-01-02T00:00:00Z",
            )
            .expect("record");
        let path = store.path("chat-1").expect("path");
        let stored = fs::read_to_string(&path).expect("read");
        for legacy in ["propose", "edit"] {
            fs::write(
                &path,
                stored.replace("\"trust\": \"task\"", &format!("\"trust\": \"{legacy}\"")),
            )
            .expect("write");
            let session = store.get("chat-1").expect("loads");
            assert_eq!(session.trust, TrustMode::Task);
            let listed = store.list().expect("list still works");
            assert_eq!(listed.len(), 2);
            assert_eq!(store.latest().expect("latest").expect("some").id, "chat-2");
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_paths_disguised_as_conversation_ids() {
        let store = ChatSessionStore::new(&workspace());
        assert!(matches!(
            store.get("../secret"),
            Err(ChatSessionError::InvalidId)
        ));
    }

    #[test]
    fn a_chat_parked_on_now_is_archived_but_kept() {
        let root = workspace();
        let store = ChatSessionStore::new(&root);
        store
            .record(
                "chat-now",
                "fake",
                &request("Fix cards"),
                &response(),
                "2026-01-01T00:00:00Z",
            )
            .expect("record");
        assert!(matches!(
            store.archive_now_card("chat-now"),
            Err(ChatSessionError::NotOnNow(_))
        ));
        let parked = store
            .park_on_now("chat-now", "2026-01-01T01:00:00Z")
            .expect("park");
        assert_eq!(parked.back_to_now.map(|flag| flag.archived), Some(false));
        let archived = store.archive_now_card("chat-now").expect("archive");
        assert_eq!(archived.back_to_now.map(|flag| flag.archived), Some(true));
        assert_eq!(store.get("chat-now").expect("kept").turns.len(), 1);
        fs::remove_dir_all(root).expect("cleanup");
    }
}
