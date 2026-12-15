//! Joining run, provider and transcript spans.

use super::*;

fn span(id: &str, parent: Option<&str>, operation: &str, start_ms: i64, end_ms: i64) -> TraceSpan {
    TraceSpan {
        span_id: id.into(),
        parent_span_id: parent.map(str::to_string),
        trace_id: "t".into(),
        conversation_id: Some("chat-1".into()),
        session_id: Some("chat-1".into()),
        operation: operation.into(),
        name: id.into(),
        agent_name: None,
        provider_name: None,
        start_ms,
        end_ms,
        duration_ms: u64::try_from(end_ms - start_ms).unwrap_or(0),
        tokens: None,
        error_type: None,
        tool_name: None,
        tool_call_id: None,
        content_ref: None,
        attributes: Vec::new(),
        ..Default::default()
    }
}

fn run(id: &str, start_ms: i64, end_ms: i64) -> TraceSpan {
    let mut run = span(id, None, "invoke_agent", start_ms, end_ms);
    run.tokens = Some(TokenUsage {
        input: 16,
        output: 960,
        cache_read: 0,
        ..Default::default()
    });
    run
}

fn by_id<'a>(spans: &'a [TraceSpan], id: &str) -> &'a TraceSpan {
    spans.iter().find(|span| span.span_id == id).expect(id)
}

#[test]
fn provider_roots_nest_under_the_run_that_was_going() {
    let runs = vec![run("run-2", 5_000, 9_000), run("run-1", 1_000, 4_000)];
    let provider = vec![
        span("llm-a", None, "chat", 1_200, 1_900),
        span("tool-a", Some("llm-a"), "execute_tool", 1_950, 1_990),
        span("llm-b", Some("gone"), "chat", 4_000 + 1_500, 6_000),
        span("orphan", None, "chat", 20_000, 20_100),
    ];
    let spans = assemble_spans(runs, provider, Vec::new());

    assert_eq!(spans[0].span_id, "run-1", "runs come first, in time order");
    assert_eq!(
        by_id(&spans, "llm-a").parent_span_id.as_deref(),
        Some("run-1")
    );
    assert_eq!(
        by_id(&spans, "tool-a").parent_span_id.as_deref(),
        Some("llm-a")
    );
    assert_eq!(
        by_id(&spans, "llm-b").parent_span_id.as_deref(),
        Some("run-2")
    );
    assert_eq!(by_id(&spans, "orphan").parent_span_id, None);
}

#[test]
fn a_provider_subagent_borrows_the_transcript_label() {
    let mut provider_agent = span("exec", None, "invoke_agent", 10, 20);
    provider_agent.tool_call_id = Some("toolu_1".into());
    let mut transcript_agent = span("chat-1-t2", Some("chat-1-t1"), "invoke_agent", 2, 2);
    transcript_agent.name = "Agent · Find the parser".into();
    transcript_agent.tool_call_id = Some("toolu_1".into());
    let spans = assemble_spans(
        Vec::new(),
        vec![provider_agent],
        vec![span("chat-1-t1", None, "chat", 1, 1), transcript_agent],
    );
    assert_eq!(spans.len(), 1, "provider spans replace the transcript");
    assert_eq!(spans[0].name, "Agent · Find the parser");
}

#[test]
fn without_telemetry_the_last_turns_take_their_run_timing() {
    let transcript = vec![
        span("t1", None, "chat", 1, 1),
        span("t2", Some("t1"), "execute_tool", 2, 2),
        span("t3", None, "chat", 3, 3),
        span("t4", Some("t3"), "execute_tool", 4, 4),
        span("t5", Some("t3"), "invoke_agent", 5, 5),
        span("t6", Some("t5"), "execute_tool", 6, 6),
    ];
    let spans = assemble_spans(vec![run("run-1", 10_000, 24_000)], Vec::new(), transcript);

    assert_eq!(spans.len(), 6, "the paired run merges into its turn");
    let old = by_id(&spans, "t1");
    assert_eq!(
        (old.start_ms, old.duration_ms, old.tokens.clone()),
        (1, 0, None)
    );
    let timed = by_id(&spans, "t3");
    assert_eq!(
        (timed.start_ms, timed.end_ms, timed.duration_ms),
        (10_000, 24_000, 14_000)
    );
    assert_eq!(timed.tokens.as_ref().map(|tokens| tokens.output), Some(960));
    let starts: Vec<i64> = ["t4", "t5", "t6"]
        .iter()
        .map(|id| by_id(&spans, id).start_ms)
        .collect();
    assert_eq!(starts, vec![10_001, 10_002, 10_003]);
}

#[test]
fn runs_alone_still_show_and_extra_runs_stay_separate() {
    let only_runs = assemble_spans(vec![run("run-1", 0, 10)], Vec::new(), Vec::new());
    assert_eq!(only_runs.len(), 1);
    let spans = assemble_spans(
        vec![run("run-1", 0, 10), run("run-2", 20, 30)],
        Vec::new(),
        vec![span("t1", None, "chat", 1, 1)],
    );
    assert_eq!(spans.len(), 2);
    assert_eq!(
        by_id(&spans, "t1").start_ms,
        20,
        "the last turn pairs with the last run"
    );
    assert_eq!(spans[0].span_id, "run-1");
}
