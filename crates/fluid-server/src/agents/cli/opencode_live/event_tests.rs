//! Tests of the event mapper, replayed over the recorded opencode fixtures and small scripted events.

use fluid_core::{AgentEvent, ToolStatus};
use serde_json::Value;

use super::events::{LiveRun, Update, nested};

fn fixture(name: &str) -> Vec<Value> {
    let text = match name {
        "shell" => include_str!("../../../../fixtures/opencode-live/shell-run.jsonl"),
        _ => include_str!("../../../../fixtures/opencode-live/subagent-run.jsonl"),
    };
    text.lines()
        .map(|line| serde_json::from_str(line).expect("fixture line is JSON"))
        .collect()
}

fn replay(run: &mut LiveRun, events: &[Value]) -> Vec<Update> {
    events.iter().map(|event| run.apply(event)).collect()
}

#[test]
fn a_running_tool_is_shown_before_it_finishes() {
    let events = fixture("shell");
    let mut run = LiveRun::new(session_of(&events));
    let mut updates = Vec::new();
    for event in &events {
        updates.push(run.apply(event));
        if event["type"] == "session.tool.called" {
            break;
        }
    }
    let started = updates.last().expect("a tool call").events.clone();
    assert!(matches!(
        started.as_slice(),
        [AgentEvent::ToolStarted(tool)]
            if tool.name == "shell" && tool.summary == "sleep 6" && tool.status == ToolStatus::Running
    ));
}

#[test]
fn a_shell_run_finishes_with_its_answer_and_no_repeated_text() {
    let events = fixture("shell");
    let mut run = LiveRun::new(session_of(&events));
    let updates = replay(&mut run, &events);
    let all: Vec<&AgentEvent> = updates.iter().flat_map(|u| u.events.iter()).collect();
    assert!(all.iter().any(|event| matches!(
        event,
        AgentEvent::ToolFinished {
            status: ToolStatus::Done,
            ..
        }
    )));
    // The answer arrives as deltas; the final text is not shown a second time.
    let texts: Vec<&str> = all
        .iter()
        .filter_map(|event| match event {
            AgentEvent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["done"]);
    assert_eq!(run.answer(), "done");
    assert!(run.idle());
}

#[test]
fn a_sub_agent_is_nested_under_its_call_while_it_runs() {
    let events = fixture("subagent");
    let mut run = LiveRun::new(session_of(&events));
    let updates = replay(&mut run, &events);
    let nested_tools: Vec<&AgentEvent> = updates
        .iter()
        .flat_map(|update| update.events.iter())
        .filter(|event| matches!(event, AgentEvent::Nested { event, .. } if matches!(event.as_ref(), AgentEvent::ToolStarted(_))))
        .collect();
    assert!(matches!(
        nested_tools.as_slice(),
        [AgentEvent::Nested { parent, event }]
            if parent == "call_61e7ea788b1240e893ca57f2"
                && matches!(event.as_ref(), AgentEvent::ToolStarted(tool) if tool.name == "shell")
    ));
}

#[test]
fn events_before_the_link_are_held_then_shown_under_the_call() {
    let mut run = LiveRun::new("root");
    let child_text = serde_json::json!({"type":"session.text.delta","data":{"sessionID":"child","assistantMessageID":"m","ordinal":0,"delta":"hi"}});
    assert!(run.apply(&child_text).events.is_empty());
    let progress = serde_json::json!({"type":"session.tool.progress","data":{"sessionID":"root","id":"call_1","metadata":{"sessionID":"child"}}});
    assert_eq!(
        run.apply(&progress).events,
        vec![nested("call_1", AgentEvent::Text("hi".into()))]
    );
}

#[test]
fn an_idle_run_waits_for_a_queued_sub_agent_result() {
    let mut run = LiveRun::new("root");
    run.apply(&serde_json::json!({"type":"session.execution.started","data":{"sessionID":"root"}}));
    run.apply(
        &serde_json::json!({"type":"session.execution.succeeded","data":{"sessionID":"root"}}),
    );
    assert!(run.idle());
    run.apply(&serde_json::json!({"type":"session.inbox.enqueued","data":{"sessionID":"root","inboxID":"i1"}}));
    assert!(!run.idle());
    run.apply(&serde_json::json!({"type":"session.inbox.delivered","data":{"sessionID":"root","inboxID":"i1"}}));
    assert!(run.idle());
}

#[test]
fn a_root_failure_carries_its_message() {
    let mut run = LiveRun::new("root");
    let update = run.apply(&serde_json::json!({"type":"session.execution.failed","data":{"sessionID":"root","error":{"message":"quota exceeded"}}}));
    assert_eq!(update.failure.as_deref(), Some("quota exceeded"));
}

#[test]
fn a_permission_request_is_returned_to_the_caller() {
    let mut run = LiveRun::new("root");
    let update = run.apply(&serde_json::json!({"type":"permission.asked","data":{"id":"per_1","sessionID":"root","action":"bash"}}));
    assert_eq!(update.permission, Some(("root".into(), "per_1".into())));
}

fn session_of(events: &[Value]) -> &str {
    events
        .iter()
        .find(|event| event["type"] == "session.created")
        .and_then(|event| event["data"]["sessionID"].as_str())
        .expect("fixture has a session")
}
