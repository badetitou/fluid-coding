//! Live progress from CLI output. Each provider prints one JSON event per line while it works; this
//! module turns those lines into `AgentEvent`s and never decides the final answer on its own: the
//! caller still parses the full stdout once the process exits (see `final_answer`).

use std::collections::HashSet;

use fluid_core::{AgentEvent, ToolActivity, ToolStatus};
use serde_json::Value;

/// Keeps track of tool calls already announced, so a tool that appears in two events is shown once.
#[derive(Debug, Default)]
pub(super) struct StreamState {
    announced: HashSet<String>,
    /// Sub-agents opencode started: the call that started each, and the session it runs in. Its
    /// events are not in this stream; they are read from the session once the run has ended.
    subagents: Vec<(String, String)>,
}

impl StreamState {
    /// Events for one line of output. Lines that are not JSON, or carry nothing to show, give none.
    pub(super) fn line(&mut self, provider_id: &str, line: &str) -> Vec<AgentEvent> {
        let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
            return Vec::new();
        };
        match provider_id {
            "claude" => {
                let events = self.claude(&value);
                // Output of a sub-agent names the tool call that started it; the top level has none.
                match str_field(&value, "parent_tool_use_id") {
                    Some(parent) => events
                        .into_iter()
                        .map(|event| AgentEvent::Nested {
                            parent: parent.clone(),
                            event: Box::new(event),
                        })
                        .collect(),
                    None => events,
                }
            }
            "opencode" => self.opencode(&value),
            _ => Vec::new(),
        }
    }

    /// `claude -p --output-format stream-json --verbose --include-partial-messages`: text arrives as
    /// `stream_event` deltas, tool calls as `assistant` blocks, their results as `user` blocks.
    /// Complete `assistant` text blocks are skipped because the deltas already carried them.
    fn claude(&mut self, value: &Value) -> Vec<AgentEvent> {
        match value.get("type").and_then(Value::as_str) {
            Some("stream_event") => {
                let delta = value.pointer("/event/delta");
                match delta
                    .and_then(|delta| delta.get("type"))
                    .and_then(Value::as_str)
                {
                    Some("text_delta") => delta
                        .and_then(|delta| delta.get("text"))
                        .and_then(Value::as_str)
                        .filter(|text| !text.is_empty())
                        .map(|text| vec![AgentEvent::Text(text.to_string())])
                        .unwrap_or_default(),
                    _ => Vec::new(),
                }
            }
            Some("assistant") => content_blocks(value)
                .iter()
                .filter(|block| block.get("type").and_then(Value::as_str) == Some("tool_use"))
                .filter_map(|block| {
                    let id = str_field(block, "id")?;
                    let name = str_field(block, "name").unwrap_or_else(|| "tool".into());
                    let summary = block.get("input").map(input_summary).unwrap_or_default();
                    self.start(id, name, summary)
                })
                .collect(),
            Some("user") => content_blocks(value)
                .iter()
                .filter(|block| block.get("type").and_then(Value::as_str) == Some("tool_result"))
                .filter_map(|block| {
                    let id = str_field(block, "tool_use_id")?;
                    let failed = block.get("is_error").and_then(Value::as_bool) == Some(true);
                    Some(AgentEvent::ToolFinished {
                        id,
                        status: if failed {
                            ToolStatus::Failed
                        } else {
                            ToolStatus::Done
                        },
                        output: block
                            .get("content")
                            .map(result_text)
                            .filter(|text| !text.is_empty()),
                    })
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// `opencode run --format json`: a `text` part is a finished text block; a `tool_use` part
    /// carries its `state`, so one event may both start and finish a tool.
    fn opencode(&mut self, value: &Value) -> Vec<AgentEvent> {
        let part = value.get("part");
        match value.get("type").and_then(Value::as_str) {
            Some("text") => part
                .and_then(|part| part.get("text"))
                .and_then(Value::as_str)
                .filter(|text| !text.trim().is_empty())
                .map(|text| vec![AgentEvent::Text(text.to_string())])
                .unwrap_or_default(),
            Some("tool_use") => {
                let Some(part) = part else {
                    return Vec::new();
                };
                let Some(id) = str_field(part, "callID").or_else(|| str_field(part, "id")) else {
                    return Vec::new();
                };
                let name = str_field(part, "tool").unwrap_or_else(|| "tool".into());
                let state = part.get("state");
                let mut events = Vec::new();
                let summary = state
                    .and_then(|state| state.get("input"))
                    .map(input_summary);
                let is_subagent = SUBAGENT_TOOLS.contains(&name.as_str());
                events.extend(self.start(id.clone(), name, summary.unwrap_or_default()));
                if is_subagent {
                    if let Some(session) = state.and_then(subagent_session) {
                        if !self.subagents.iter().any(|(call, _)| *call == id) {
                            self.subagents.push((id.clone(), session));
                        }
                    }
                }
                let status = state
                    .and_then(|state| state.get("status"))
                    .and_then(Value::as_str);
                match status {
                    Some("completed") | Some("error") => events.push(AgentEvent::ToolFinished {
                        id,
                        status: if status == Some("error") {
                            ToolStatus::Failed
                        } else {
                            ToolStatus::Done
                        },
                        output: state
                            .and_then(|state| state.get("output"))
                            .map(result_text)
                            .filter(|text| !text.is_empty()),
                    }),
                    _ => {}
                }
                events
            }
            _ => Vec::new(),
        }
    }

    /// The sub-agents this stream started, as (call id, session id).
    pub(super) fn subagents(&self) -> &[(String, String)] {
        &self.subagents
    }

    /// A tool start, once per id.
    fn start(&mut self, id: String, name: String, summary: String) -> Option<AgentEvent> {
        if !self.announced.insert(id.clone()) {
            return None;
        }
        Some(AgentEvent::ToolStarted(ToolActivity {
            id,
            name,
            summary: ToolActivity::preview(&summary),
            status: ToolStatus::Running,
            output: None,
            run: None,
            position: 0,
            question: None,
        }))
    }
}

/// Tool names opencode uses for a sub-agent.
const SUBAGENT_TOOLS: [&str; 2] = ["subagent", "task"];

/// The session a sub-agent runs in, from the metadata opencode attaches to its call. The id sits
/// under `metadata.sessionID`, or one level deeper under `metadata.metadata`.
fn subagent_session(state: &Value) -> Option<String> {
    let metadata = state.get("metadata")?;
    str_field(metadata, "sessionID").or_else(|| {
        metadata
            .get("metadata")
            .and_then(|inner| str_field(inner, "sessionID"))
    })
}

/// The events of a sub-agent, read from its exported session (`opencode session export`). Its
/// text and tool calls are nested under the call that started it. Reasoning is not shown.
pub(super) fn transcript_events(export: &Value, parent: &str) -> Vec<AgentEvent> {
    let nested = |event: AgentEvent| AgentEvent::Nested {
        parent: parent.to_string(),
        event: Box::new(event),
    };
    let mut events = Vec::new();
    let messages = export.get("messages").and_then(Value::as_array);
    for message in messages.into_iter().flatten() {
        if message.get("type").and_then(Value::as_str) != Some("assistant") {
            continue;
        }
        let blocks = message.get("content").and_then(Value::as_array);
        for block in blocks.into_iter().flatten() {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(text) =
                        str_field(block, "text").filter(|text| !text.trim().is_empty())
                    {
                        events.push(nested(AgentEvent::Text(text)));
                    }
                }
                Some("tool") => {
                    let (Some(id), Some(state)) = (str_field(block, "id"), block.get("state"))
                    else {
                        continue;
                    };
                    let name = str_field(block, "name").unwrap_or_else(|| "tool".into());
                    let summary = state.get("input").map(input_summary).unwrap_or_default();
                    events.push(nested(AgentEvent::ToolStarted(ToolActivity {
                        id: id.clone(),
                        name,
                        summary: ToolActivity::preview(&summary),
                        status: ToolStatus::Running,
                        output: None,
                        run: None,
                        position: 0,
                        question: None,
                    })));
                    match state.get("status").and_then(Value::as_str) {
                        Some("completed") => events.push(nested(AgentEvent::ToolFinished {
                            id,
                            status: ToolStatus::Done,
                            output: state
                                .get("content")
                                .map(result_text)
                                .filter(|text| !text.is_empty()),
                        })),
                        Some("error") => events.push(nested(AgentEvent::ToolFinished {
                            id,
                            status: ToolStatus::Failed,
                            output: state
                                .get("error")
                                .map(result_text)
                                .filter(|text| !text.is_empty()),
                        })),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    events
}

/// The final answer text of a finished run, when the provider reports one as a result event.
/// Claude's `result` event carries the whole answer; opencode's answer is its text parts.
pub(super) fn final_answer(provider_id: &str, stdout: &str) -> Option<String> {
    match provider_id {
        "claude" => claude_result(stdout),
        _ => None,
    }
}

fn claude_result(stdout: &str) -> Option<String> {
    let mut found = None;
    for line in stdout.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if value.get("type").and_then(Value::as_str) == Some("result") {
            found = value
                .get("result")
                .and_then(Value::as_str)
                .map(str::to_string);
        }
    }
    found.filter(|text| !text.trim().is_empty())
}

fn content_blocks(value: &Value) -> Vec<Value> {
    value
        .pointer("/message/content")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn str_field(value: &Value, name: &str) -> Option<String> {
    value.get(name).and_then(Value::as_str).map(str::to_string)
}

/// The part of a tool's input a reader needs at a glance: a command, a path or a pattern. Other
/// inputs fall back to their compact JSON.
pub(super) fn input_summary(input: &Value) -> String {
    const KEYS: [&str; 7] = [
        "command",
        "file_path",
        "path",
        "pattern",
        "url",
        "query",
        "description",
    ];
    if let Some(text) = KEYS
        .iter()
        .find_map(|key| input.get(*key).and_then(Value::as_str))
    {
        return text.to_string();
    }
    if input.is_null() {
        return String::new();
    }
    input.to_string()
}

/// A tool result as text: a plain string, or the text blocks of a content array.
fn result_text(content: &Value) -> String {
    match content {
        Value::String(text) => ToolActivity::preview(text.trim()),
        Value::Array(blocks) => {
            let text: Vec<&str> = blocks
                .iter()
                .filter_map(|block| block.get("text").and_then(Value::as_str))
                .collect();
            ToolActivity::preview(text.join("\n").trim())
        }
        Value::Null => String::new(),
        other => ToolActivity::preview(&other.to_string()),
    }
}

/// `--output-format json` in a user's command would print one document at the end, so progress
/// would never reach us. Claude gets the stream format and the flags that include partial text.
pub(super) fn streamed_argv(provider_id: &str, argv: &[String]) -> Vec<String> {
    if provider_id != "claude" {
        return argv.to_vec();
    }
    let mut out = Vec::with_capacity(argv.len() + 4);
    let mut skip_next = false;
    for arg in argv {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg == "--output-format" {
            // The format's value follows as its own argument; replace both.
            skip_next = true;
            out.push(arg.clone());
            out.push("stream-json".into());
        } else if arg.starts_with("--output-format=") {
            out.push("--output-format=stream-json".into());
        } else {
            out.push(arg.clone());
        }
    }
    let has_format = argv
        .iter()
        .any(|arg| arg == "--output-format" || arg.starts_with("--output-format="));
    if !has_format {
        out.push("--output-format".into());
        out.push("stream-json".into());
    }
    for flag in ["--verbose", "--include-partial-messages"] {
        if !out.iter().any(|arg| arg == flag) {
            out.push(flag.into());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLAUDE_TOOL: &str = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{"command":"cargo test -p fluid-core"}}]}}"#;
    const CLAUDE_RESULT_OK: &str = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"test result: ok"}]}}"#;
    const CLAUDE_RESULT_FAILED: &str = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_2","content":[{"type":"text","text":"boom"}],"is_error":true}]}}"#;
    const CLAUDE_DELTA: &str = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}}}"#;

    #[test]
    fn claude_text_deltas_stream_as_they_arrive() {
        let mut state = StreamState::default();
        assert_eq!(
            state.line("claude", CLAUDE_DELTA),
            vec![AgentEvent::Text("Hel".into())]
        );
    }

    #[test]
    fn claude_tool_call_starts_once_and_finishes_with_its_result() {
        let mut state = StreamState::default();
        let started = state.line("claude", CLAUDE_TOOL);
        assert_eq!(
            started,
            vec![AgentEvent::ToolStarted(ToolActivity {
                id: "toolu_1".into(),
                name: "Bash".into(),
                summary: "cargo test -p fluid-core".into(),
                status: ToolStatus::Running,
                output: None,
                run: None,
                position: 0,
                question: None,
            })]
        );
        // The same block repeated in a later event is not a second call.
        assert!(state.line("claude", CLAUDE_TOOL).is_empty());
        assert_eq!(
            state.line("claude", CLAUDE_RESULT_OK),
            vec![AgentEvent::ToolFinished {
                id: "toolu_1".into(),
                status: ToolStatus::Done,
                output: Some("test result: ok".into()),
            }]
        );
    }

    #[test]
    fn claude_failed_tool_result_is_marked_failed_with_its_text() {
        let mut state = StreamState::default();
        assert_eq!(
            state.line("claude", CLAUDE_RESULT_FAILED),
            vec![AgentEvent::ToolFinished {
                id: "toolu_2".into(),
                status: ToolStatus::Failed,
                output: Some("boom".into()),
            }]
        );
    }

    #[test]
    fn opencode_text_and_tool_parts_map_to_events() {
        let mut state = StreamState::default();
        let text = r#"{"type":"text","part":{"text":"Done."}}"#;
        assert_eq!(
            state.line("opencode", text),
            vec![AgentEvent::Text("Done.".into())]
        );
        let tool = r#"{"type":"tool_use","part":{"callID":"c1","tool":"read","state":{"status":"completed","input":{"file_path":"src/lib.rs"},"output":"fn main() {}"}}}"#;
        let events = state.line("opencode", tool);
        assert_eq!(events.len(), 2);
        assert!(
            matches!(&events[0], AgentEvent::ToolStarted(tool) if tool.summary == "src/lib.rs")
        );
        assert_eq!(
            events[1],
            AgentEvent::ToolFinished {
                id: "c1".into(),
                status: ToolStatus::Done,
                output: Some("fn main() {}".into()),
            }
        );
    }

    #[test]
    fn claude_sub_agent_output_is_nested_under_its_task_call() {
        let mut state = StreamState::default();
        let task = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"task_1","name":"Task","input":{"description":"Find the parser","prompt":"long prompt"}}]}}"#;
        let started = state.line("claude", task);
        assert!(matches!(
            &started[0],
            AgentEvent::ToolStarted(tool) if tool.name == "Task" && tool.summary == "Find the parser"
        ));
        let inner = r#"{"type":"stream_event","parent_tool_use_id":"task_1","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Looking."}}}"#;
        assert_eq!(
            state.line("claude", inner),
            vec![AgentEvent::Nested {
                parent: "task_1".into(),
                event: Box::new(AgentEvent::Text("Looking.".into())),
            }]
        );
    }

    #[test]
    fn opencode_subagent_call_records_its_session() {
        let mut state = StreamState::default();
        let call = r#"{"type":"tool_use","part":{"id":"call_sub","tool":"subagent","state":{"status":"completed","input":{"description":"Read note.txt","prompt":"long"},"output":"started","metadata":{"metadata":{"sessionID":"ses_child"}}}}}"#;
        let events = state.line("opencode", call);
        assert!(matches!(
            &events[0],
            AgentEvent::ToolStarted(tool) if tool.name == "subagent" && tool.summary == "Read note.txt"
        ));
        assert_eq!(
            state.subagents(),
            [("call_sub".to_string(), "ses_child".to_string())]
        );
    }

    #[test]
    fn an_exported_sub_agent_session_becomes_nested_events() {
        let export: Value = serde_json::from_str(
            r#"{"messages":[
                {"type":"user","text":"Read note.txt"},
                {"type":"assistant","content":[
                    {"type":"reasoning","text":"thinking"},
                    {"type":"tool","id":"call_r","name":"read","state":{"status":"completed","input":{"path":"note.txt"},"content":[{"type":"text","text":"1: hello"}]}}
                ]},
                {"type":"assistant","content":[{"type":"text","text":"hello"}]},
                {"type":"idle","outcome":"succeeded"}
            ]}"#,
        )
        .expect("export json");
        let nested = |event| AgentEvent::Nested {
            parent: "call_sub".into(),
            event: Box::new(event),
        };
        assert_eq!(
            transcript_events(&export, "call_sub"),
            vec![
                nested(AgentEvent::ToolStarted(ToolActivity {
                    id: "call_r".into(),
                    name: "read".into(),
                    summary: "note.txt".into(),
                    status: ToolStatus::Running,
                    output: None,
                    run: None,
                    position: 0,
                    question: None,
                })),
                nested(AgentEvent::ToolFinished {
                    id: "call_r".into(),
                    status: ToolStatus::Done,
                    output: Some("1: hello".into()),
                }),
                nested(AgentEvent::Text("hello".into())),
            ]
        );
    }

    #[test]
    fn non_json_and_unknown_lines_give_no_events() {
        let mut state = StreamState::default();
        assert!(state.line("claude", "Loading plugins…").is_empty());
        assert!(
            state
                .line("claude", r#"{"type":"system","subtype":"init"}"#)
                .is_empty()
        );
        assert!(state.line("codex", CLAUDE_TOOL).is_empty());
    }

    #[test]
    fn final_answer_is_the_result_event_of_claude() {
        let stdout = format!(
            "{}\n{CLAUDE_TOOL}\n{}\n",
            r#"{"type":"system","subtype":"init"}"#,
            r#"{"type":"result","subtype":"success","result":"{\"messages\":[\"ok\"]}"}"#
        );
        assert_eq!(
            final_answer("claude", &stdout).as_deref(),
            Some(r#"{"messages":["ok"]}"#)
        );
        assert_eq!(final_answer("opencode", &stdout), None);
    }

    #[test]
    fn claude_json_output_is_upgraded_to_the_stream_format() {
        let argv: Vec<String> = "claude -p --output-format json"
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let streamed = streamed_argv("claude", &argv);
        assert_eq!(
            streamed,
            [
                "claude",
                "-p",
                "--output-format",
                "stream-json",
                "--verbose",
                "--include-partial-messages"
            ]
        );
        // Flags the user already set are kept, not duplicated.
        let already: Vec<String> =
            "claude -p --output-format=stream-json --verbose --include-partial-messages"
                .split_whitespace()
                .map(str::to_string)
                .collect();
        assert_eq!(streamed_argv("claude", &already), already);
        // Other providers keep their command untouched.
        assert_eq!(streamed_argv("opencode", &argv), argv);
    }
}
