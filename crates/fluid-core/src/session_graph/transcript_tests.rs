//! Spans rebuilt from a chat transcript, and the graph they produce.

use super::*;
use crate::TrustMode;
use crate::sessions::{AgentTranscript, ChatSession, ChatTurn, ToolActivity, ToolStatus};

fn tool(id: &str, name: &str, status: ToolStatus) -> ToolActivity {
    ToolActivity {
        id: id.into(),
        name: name.into(),
        summary: format!("{name} input"),
        status,
        output: None,
        run: None,
        position: 0,
        question: None,
        at: None,
        ended_at: None,
    }
}

fn turn(prompt: &str, tools: Vec<ToolActivity>) -> ChatTurn {
    ChatTurn {
        prompt: prompt.into(),
        agent_session: String::new(),
        messages: Vec::new(),
        patches: Vec::new(),
        narrative: None,
        created_at: "2026-11-27T10:00:00Z".into(),
        pending: false,
        tools,
        attachments: Vec::new(),
        context: None,
        model: None,
        usage: None,
        started_at: None,
        ended_at: None,
        cost: None,
    }
}

fn chat(turns: Vec<ChatTurn>) -> ChatSession {
    ChatSession {
        id: "chat-1".into(),
        title: "Fix the parser".into(),
        created_at: "2026-11-27T10:00:00Z".into(),
        updated_at: "2026-11-27T10:00:00Z".into(),
        task_key: String::new(),
        agent: "claude".into(),
        trust: TrustMode::Auto,
        turns,
    }
}

fn with_subagent() -> ChatSession {
    let mut task = tool("task_1", "Task", ToolStatus::Done);
    task.summary = "Find the parser".into();
    task.run = Some(AgentTranscript {
        messages: vec!["Looking.".into()],
        tools: vec![
            tool("in_1", "Grep", ToolStatus::Done),
            tool("in_2", "Read", ToolStatus::Done),
        ],
        open: false,
    });
    chat(vec![
        turn(
            "Fix the parser",
            vec![
                tool("a", "Read", ToolStatus::Done),
                tool("b", "Bash", ToolStatus::Failed),
                task,
                tool("c", "Edit", ToolStatus::Done),
            ],
        ),
        turn("Now add a test", vec![tool("d", "Write", ToolStatus::Done)]),
    ])
}

fn trace(chat: &ChatSession) -> SessionTrace {
    SessionTrace {
        sessions: vec![TraceSession {
            id: chat.id.clone(),
            title: chat.title.clone(),
            agent: chat.agent.clone(),
            provider: chat.agent.clone(),
            conversation_id: Some(chat.id.clone()),
            start_ms: 0,
            end_ms: 0,
        }],
        spans: transcript_spans(chat),
    }
}

#[test]
fn every_turn_tool_and_subagent_becomes_a_span_in_order() {
    let spans = transcript_spans(&with_subagent());
    let ops: Vec<(&str, &str)> = spans
        .iter()
        .map(|span| (span.operation.as_str(), span.name.as_str()))
        .collect();
    assert_eq!(
        ops,
        vec![
            ("chat", "Fix the parser"),
            ("execute_tool", "Read"),
            ("execute_tool", "Bash"),
            ("invoke_agent", "Task · Find the parser"),
            ("execute_tool", "Grep"),
            ("execute_tool", "Read"),
            ("execute_tool", "Edit"),
            ("chat", "Now add a test"),
            ("execute_tool", "Write"),
        ]
    );
    assert!(
        spans
            .windows(2)
            .all(|pair| pair[0].start_ms < pair[1].start_ms)
    );
    assert!(spans.iter().all(|span| span.duration_ms == 0));
    assert_eq!(spans[2].error_type.as_deref(), Some("tool_error"));
    assert_eq!(spans[4].parent_span_id, Some(spans[3].span_id.clone()));
    assert_eq!(spans[6].parent_span_id, Some(spans[0].span_id.clone()));
}

#[test]
fn a_transcript_graph_shows_the_subagent_and_its_calls() {
    let chat = with_subagent();
    let graph = build_session_graph(&trace(&chat), &GraphOptions::default());

    let subagent = graph
        .nodes
        .iter()
        .find(|node| node.kind == "subagent")
        .expect("subagent node");
    assert_eq!(subagent.label, "Task · Find the parser");
    let turns = graph
        .nodes
        .iter()
        .filter(|node| node.kind == "turn")
        .count();
    assert_eq!(turns, 2);
    assert_eq!(graph.stats.tool_call_count, 6);
    // The sub-agent's own 2 calls sit inside its box; the turn's 4 arrive on edges.
    let batched: u32 = graph.edges.iter().map(|edge| edge.call_count).sum();
    assert_eq!(batched, 4);
    let inner = graph
        .nodes
        .iter()
        .find(|node| node.kind == "toolBatch" && node.parent_id.as_deref() == Some(&subagent.id))
        .expect("the sub-agent's calls are grouped under it");
    assert!(subagent.children.contains(&inner.id));
    assert_eq!(inner.label, "2 tool calls");
}

#[test]
fn calls_after_a_subagent_returns_stay_with_the_turn() {
    let chat = with_subagent();
    let graph = build_session_graph(&trace(&chat), &GraphOptions::default());

    let first_turn = graph
        .nodes
        .iter()
        .find(|node| node.kind == "turn")
        .expect("turn");
    let after = graph
        .nodes
        .iter()
        .find(|node| node.kind == "toolBatch" && node.label == "Edit")
        .expect("the call after the sub-agent has its own batch");
    assert_eq!(after.parent_id.as_deref(), Some(first_turn.id.as_str()));
    let subagent = graph
        .nodes
        .iter()
        .find(|node| node.kind == "subagent")
        .expect("subagent");
    let inside: Vec<&str> = graph
        .nodes
        .iter()
        .filter(|node| node.parent_id.as_deref() == Some(subagent.id.as_str()))
        .map(|node| node.label.as_str())
        .collect();
    assert_eq!(inside, ["2 tool calls"]);
}

#[test]
fn an_empty_transcript_gives_no_spans_and_blank_prompts_get_a_label() {
    assert!(transcript_spans(&chat(Vec::new())).is_empty());
    let spans = transcript_spans(&chat(vec![turn("  ", Vec::new())]));
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].name, "Turn 1");
}

#[test]
fn long_prompts_are_clipped_to_their_first_line() {
    let long = format!("{}\nsecond line", "x".repeat(200));
    let spans = transcript_spans(&chat(vec![turn(&long, Vec::new())]));
    assert_eq!(spans[0].name.chars().count(), 81);
    assert!(spans[0].name.ends_with('…'));
}

#[test]
fn span_ids_are_short_safe_and_unique() {
    let spans = transcript_spans(&with_subagent());
    let mut ids: Vec<&str> = spans.iter().map(|span| span.span_id.as_str()).collect();
    assert!(ids.iter().all(|id| {
        id.len() <= 80
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    }));
    assert_eq!(ids[0], "chat-1-t1");
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), spans.len());
}

fn timed(id: &str, at: Option<&str>, ended: Option<&str>) -> ToolActivity {
    let mut call = tool(id, "Bash", ToolStatus::Done);
    call.at = at.map(Into::into);
    call.ended_at = ended.map(Into::into);
    call
}

fn timing_of(span: &TraceSpan) -> Option<&str> {
    span.attributes
        .iter()
        .find(|attribute| attribute.key == "fluid.timing")
        .map(|attribute| attribute.value.as_str())
}

#[test]
fn a_call_with_both_times_gets_a_real_start_and_duration() {
    let call = timed(
        "a",
        Some("2026-12-02T10:00:00Z"),
        Some("2026-12-02T10:00:03Z"),
    );
    let spans = transcript_spans(&chat(vec![turn("go", vec![call])]));
    assert_eq!(spans[1].start_ms, 1_796_205_600_000);
    assert_eq!(spans[1].duration_ms, 3_000);
    assert_eq!(spans[1].end_ms, 1_796_205_603_000);
    assert_eq!(timing_of(&spans[1]), Some("recorded"));
}

#[test]
fn a_call_with_a_start_only_keeps_a_zero_duration_and_says_so() {
    let call = timed("a", Some("2026-12-02T10:00:00Z"), None);
    let spans = transcript_spans(&chat(vec![turn("go", vec![call])]));
    assert_eq!(spans[1].start_ms, 1_796_205_600_000);
    assert_eq!(spans[1].duration_ms, 0);
    assert_eq!(timing_of(&spans[1]), Some("no-end"));
}

#[test]
fn an_unparsable_time_falls_back_to_no_timing() {
    let call = timed("a", Some("yesterday"), Some("later"));
    let spans = transcript_spans(&chat(vec![turn("go", vec![call])]));
    assert_eq!(spans[1].duration_ms, 0);
    assert_eq!(timing_of(&spans[1]), None);
}

#[test]
fn real_times_keep_transcript_order_across_calls_without_a_time() {
    let late = timed("a", Some("2026-12-02T10:00:09Z"), None);
    let early = timed("b", Some("2026-12-02T10:00:01Z"), None);
    let none = timed("c", None, None);
    let spans = transcript_spans(&chat(vec![
        turn("one", vec![late, early, none]),
        turn("two", vec![tool("d", "Read", ToolStatus::Done)]),
    ]));
    assert!(
        spans
            .windows(2)
            .all(|pair| pair[0].start_ms <= pair[1].start_ms)
    );
    assert_eq!(spans[3].start_ms, spans[1].start_ms);
}

#[test]
fn a_chat_stored_before_timing_still_builds_with_no_timing() {
    let old = r#"{"id":"c","title":"t","createdAt":"x","updatedAt":"x","taskKey":"","agent":"claude","trust":"auto",
        "turns":[{"prompt":"p","agentSession":"","messages":[],"patches":[],"pending":false,"createdAt":"x","tools":[{"id":"a","name":"Bash","status":"done"}]}]}"#;
    let chat: ChatSession = serde_json::from_str(old).expect("old chat");
    assert!(chat.turns[0].tools[0].ended_at.is_none());
    let spans = transcript_spans(&chat);
    assert_eq!(spans.len(), 2);
    assert!(
        spans
            .iter()
            .all(|s| s.duration_ms == 0 && timing_of(s).is_none())
    );
    assert!(spans[0].start_ms < spans[1].start_ms);
    let graph = build_session_graph(&trace(&chat), &GraphOptions::default());
    assert_eq!(graph.stats.tool_call_count, 1);
}
