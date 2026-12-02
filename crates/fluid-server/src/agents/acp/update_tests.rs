use fluid_core::{AgentEvent, ToolStatus};
use serde_json::Value;

use super::*;

fn fixture(name: &str) -> Value {
    let all: Value =
        serde_json::from_str(include_str!("../../../fixtures/acp/session-updates.json"))
            .expect("fixture is JSON");
    all["updates"][name].clone()
}

fn events(name: &str) -> Vec<AgentEvent> {
    Mapper::default().params(&fixture(name))
}

/// The updates of the opencode 2.4.2 recording, in order, as mapped by one mapper.
fn recorded() -> Vec<AgentEvent> {
    let mut mapper = Mapper::default();
    let mut events: Vec<AgentEvent> =
        include_str!("../../../fixtures/acp/opencode-2.4.2-shell-run.jsonl")
            .lines()
            .flat_map(|line| mapper.params(&serde_json::from_str(line).expect("recorded line")))
            .collect();
    events.extend(mapper.flush());
    events
}

#[test]
fn a_real_opencode_run_shows_each_shell_call_with_its_command_and_output() {
    let events = recorded();
    let started: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::ToolStarted(tool) => Some((tool.name.as_str(), tool.summary.as_str())),
            _ => None,
        })
        .collect();
    // The recording announces both calls as `pending` titled `shell`; the command comes with the update.
    assert_eq!(
        started,
        [
            ("shell", "echo acp-ok"),
            ("shell", "echo \"$OPENCODE_SESSION_ID\"")
        ]
    );
    let outputs: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::ToolFinished {
                status: ToolStatus::Done,
                output,
                ..
            } => output.as_deref(),
            _ => None,
        })
        .collect();
    assert_eq!(outputs.len(), 2);
    assert!(outputs.contains(&"acp-ok"));
}

#[test]
fn a_real_opencode_run_streams_its_answer_as_text_without_thoughts() {
    let text: String = recorded()
        .into_iter()
        .filter_map(|event| match event {
            AgentEvent::Text(text) => Some(text),
            _ => None,
        })
        .collect();
    assert!(text.starts_with("{\"agent\":\"opencode\""), "{text}");
    assert!(text.contains("\"result\":\"acp-ok\""), "{text}");
    assert!(!text.contains("Let me"), "thoughts are not text");
}

#[test]
fn a_pending_call_that_never_moves_is_shown_when_the_turn_ends() {
    let mut mapper = Mapper::default();
    let pending = serde_json::json!({ "sessionId": "s", "update": {
        "sessionUpdate": "tool_call", "toolCallId": "c", "title": "Wait", "kind": "other", "status": "pending" } });
    assert!(mapper.params(&pending).is_empty());
    assert!(matches!(mapper.flush().as_slice(), [AgentEvent::ToolStarted(tool)] if tool.id == "c"));
    assert!(mapper.flush().is_empty());
}

#[test]
fn a_call_is_started_only_once() {
    let mut mapper = Mapper::default();
    let first = fixture("shell_started");
    assert_eq!(mapper.params(&first).len(), 1);
    assert!(mapper.params(&first).is_empty());
}

#[test]
fn a_message_chunk_is_text() {
    assert_eq!(events("message"), [AgentEvent::Text("Looking at ".into())]);
}

#[test]
fn a_non_text_message_chunk_is_skipped() {
    assert!(events("message_image").is_empty());
}

#[test]
fn a_tool_call_starts_a_shell_tool_with_its_command_as_summary() {
    let found = events("shell_started");
    let [AgentEvent::ToolStarted(tool)] = found.as_slice() else {
        panic!("one started tool: {found:?}");
    };
    assert_eq!(tool.id, "call-1");
    assert_eq!(tool.name, "shell");
    assert_eq!(tool.summary, "ls -la");
    assert_eq!(tool.status, ToolStatus::Running);
}

#[test]
fn an_update_that_is_not_finished_shows_nothing() {
    assert!(events("shell_progress").is_empty());
}

#[test]
fn a_completed_update_finishes_the_call_with_its_text() {
    assert_eq!(
        events("shell_done"),
        [AgentEvent::ToolFinished {
            id: "call-1".into(),
            status: ToolStatus::Done,
            output: Some("Cargo.toml".into()),
        }]
    );
}

#[test]
fn a_failed_update_finishes_the_call_as_failed_with_the_raw_output() {
    assert_eq!(
        events("shell_failed"),
        [AgentEvent::ToolFinished {
            id: "call-1".into(),
            status: ToolStatus::Failed,
            output: Some("exit 2".into()),
        }]
    );
}

#[test]
fn a_call_reported_already_finished_starts_then_finishes() {
    let found = events("read_done_at_once");
    let [
        AgentEvent::ToolStarted(tool),
        AgentEvent::ToolFinished { id, status, output },
    ] = found.as_slice()
    else {
        panic!("started then finished: {found:?}");
    };
    assert_eq!(
        (tool.name.as_str(), tool.summary.as_str()),
        ("read", "src/lib.rs")
    );
    assert_eq!(id, "call-2");
    assert_eq!(*status, ToolStatus::Done);
    assert_eq!(output.as_deref(), Some("pub mod a;"));
}

#[test]
fn a_diff_is_reported_by_its_path() {
    let found = events("edit_done");
    let [AgentEvent::ToolFinished { output, .. }] = found.as_slice() else {
        panic!("finished: {found:?}");
    };
    assert_eq!(output.as_deref(), Some("Edited /w/src/lib.rs"));
}

#[test]
fn an_other_kind_keeps_the_agents_own_tool_name() {
    let mut mapper = Mapper::default();
    assert!(
        mapper.params(&fixture("other_tool")).is_empty(),
        "pending is held"
    );
    let found = mapper.flush();
    let [AgentEvent::ToolStarted(tool)] = found.as_slice() else {
        panic!("one started tool: {found:?}");
    };
    assert_eq!(tool.name, "task");
    assert_eq!(tool_name(ToolKind::Other, None), "tool");
}

#[test]
fn thoughts_plans_and_context_usage_are_skipped() {
    for name in ["thought", "plan"] {
        assert!(events(name).is_empty(), "{name}");
    }
}

#[test]
fn a_usage_update_is_the_context_the_agent_reports() {
    assert_eq!(
        events("usage"),
        vec![AgentEvent::Context(fluid_core::ContextUsage {
            used: 10,
            size: 100
        })]
    );
}

#[test]
fn an_unknown_or_malformed_update_is_skipped_not_fatal() {
    assert!(events("unknown").is_empty());
    assert!(events("malformed").is_empty());
    assert!(Mapper::default().params(&Value::Null).is_empty());
}

#[test]
fn end_of_turn_usage_maps_to_token_usage() {
    let usage: Usage = serde_json::from_value(serde_json::json!({
        "totalTokens": 30, "inputTokens": 20, "outputTokens": 10, "cachedReadTokens": 5
    }))
    .expect("usage");
    assert_eq!(
        usage_event(&usage),
        AgentEvent::Usage(fluid_core::TokenUsage {
            input: 20,
            output: 10,
            cache_read: 5
        })
    );
}

#[test]
fn started_calls_hand_out_their_raw_input_once() {
    let update = |body: Value| serde_json::json!({ "sessionId": "s", "update": body });
    let mut mapper = Mapper::default();
    mapper.params(&update(serde_json::json!({
        "sessionUpdate": "tool_call", "toolCallId": "d1", "title": "fluid: delegate",
        "kind": "other", "status": "in_progress",
        "rawInput": { "member": "builder", "task": "x" }
    })));
    mapper.params(&update(serde_json::json!({
        "sessionUpdate": "tool_call", "toolCallId": "d2", "title": "Read",
        "kind": "read", "status": "in_progress"
    })));
    let started = mapper.drain_started();
    assert_eq!(
        started.len(),
        1,
        "a call with no input has nothing to report"
    );
    assert_eq!(started[0].0, "d1");
    assert_eq!(started[0].1["member"], "builder");
    assert!(mapper.drain_started().is_empty());
}

/// The real recording (opencode 2.4.2, `fixtures/acp/opencode-2.4.2-mcp-delegate.jsonl`): the
/// lead's `delegate` call is announced as `execute` with an empty raw input, and the arguments
/// only arrive with the first update.
#[test]
fn the_recorded_opencode_call_is_matched_by_the_bridge_arguments() {
    let mut mapper = Mapper::default();
    let mut observed = Vec::new();
    for line in include_str!("../../../fixtures/acp/opencode-2.4.2-mcp-delegate.jsonl").lines() {
        mapper.params(&serde_json::from_str(line).expect("recorded line"));
        observed.extend(mapper.drain_started());
    }
    let mut calls: Vec<_> = observed
        .iter()
        .filter_map(|(id, input)| {
            crate::agents::team::delegate_args(input).map(|args| (id.as_str(), args))
        })
        .collect();
    // The team run keeps the first complete input of each call; later repeats are ignored.
    calls.dedup();
    assert_eq!(
        calls,
        [(
            "call_c63ea04670df47c2b631380b",
            (
                "reviewer".to_string(),
                "Count the files in the repo root (not .git) and report the number".to_string()
            )
        )]
    );
}

/// The real recording (claude-agent-acp 0.113.0, `fixtures/acp/claude-agent-acp-0.113.0-mcp-delegate.jsonl`):
/// the `delegate` call stays `pending` until it completes, and its arguments stream in as raw input
/// updates. The call must show as running (and be matched) before the delegation finishes.
#[test]
fn the_recorded_claude_call_starts_and_is_matched_while_it_is_still_pending() {
    let mut mapper = Mapper::default();
    let mut observed = Vec::new();
    let mut events = Vec::new();
    for line in
        include_str!("../../../fixtures/acp/claude-agent-acp-0.113.0-mcp-delegate.jsonl").lines()
    {
        let line: Value = serde_json::from_str(line).expect("recorded line");
        if line["dir"] != "agent->client" || line["msg"]["method"] != "session/update" {
            continue;
        }
        events.extend(mapper.params(&line["msg"]["params"]));
        observed.extend(mapper.drain_started());
    }
    let id = "toolu_01WFxvDew9Tu4pL8Lm2jsCPD";
    let mut calls: Vec<_> = observed
        .iter()
        .filter_map(|(id, input)| {
            crate::agents::team::delegate_args(input).map(|args| (id.as_str(), args))
        })
        .collect();
    calls.dedup();
    assert_eq!(
        calls,
        [(
            id,
            (
                "reviewer".to_string(),
                "Count the files in the repo root (not .git) and report the number".to_string()
            )
        )]
    );
    let started = events.iter().position(
        |event| matches!(event, AgentEvent::ToolStarted(tool) if tool.id == id && tool.name == "mcp__fluid__delegate"),
    );
    let finished = events
        .iter()
        .position(|event| matches!(event, AgentEvent::ToolFinished { id: done, .. } if done == id));
    assert!(started < finished && started.is_some(), "{events:?}");
}
