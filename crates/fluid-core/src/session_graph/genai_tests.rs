use super::*;

const OLD_SPAN: &str = r#"{
  "spanId": "s1", "parentSpanId": null, "traceId": "t1", "conversationId": "c1",
  "sessionId": "chat", "operation": "invoke_agent", "name": "run", "agentName": null,
  "providerName": null, "startMs": 0, "endMs": 10, "durationMs": 10, "tokens": null,
  "errorType": null, "toolName": null, "toolCallId": null, "contentRef": null, "attributes": []
}"#;

#[test]
fn a_span_stored_before_the_genai_fields_still_reads_and_builds_a_graph() {
    let span: TraceSpan = serde_json::from_str(OLD_SPAN).expect("old span");
    assert!(span.agent_id.is_none() && span.request_model.is_none() && span.skill_name.is_none());
    assert!(span.finish_reasons.is_empty());
    let trace = SessionTrace {
        sessions: vec![TraceSession {
            id: "chat".into(),
            title: "Chat".into(),
            agent: "fluid".into(),
            provider: "claude-code".into(),
            conversation_id: Some("c1".into()),
            start_ms: 0,
            end_ms: 10,
        }],
        spans: vec![span],
    };
    let graph = build_session_graph(&trace, &GraphOptions::default());
    assert!(!graph.nodes.is_empty());
}

#[test]
fn the_shared_fixture_carries_genai_fields_on_its_root_span() {
    let json = include_str!("../../../../fixtures/contracts/session-graph.json");
    let trace: SessionTrace = serde_json::from_str(json).expect("fixture");
    let root = trace
        .spans
        .iter()
        .find(|s| s.span_id == "span-root")
        .expect("root");
    assert_eq!(root.request_model.as_deref(), Some("claude-sonnet"));
    assert_eq!(root.finish_reasons, ["stop"]);
    assert!(trace.spans.iter().any(|s| s.agent_id.is_none()));
}

#[test]
fn old_token_json_reads_with_zero_cache_write_and_reasoning() {
    let tokens: TokenUsage =
        serde_json::from_str(r#"{"input":10,"output":4,"cacheRead":2}"#).expect("old tokens");
    assert_eq!((tokens.cache_write, tokens.reasoning_output), (0, 0));
    assert_eq!((tokens.input, tokens.output, tokens.cache_read), (10, 4, 2));
}

#[test]
fn the_shared_fixture_carries_cache_write_and_reasoning_tokens() {
    let json = include_str!("../../../../fixtures/contracts/session-graph.json");
    let trace: SessionTrace = serde_json::from_str(json).expect("fixture");
    let tokens = trace
        .spans
        .iter()
        .find_map(|s| s.tokens.as_ref().filter(|t| t.cache_write > 0))
        .expect("tokens with cache write");
    assert_eq!((tokens.cache_write, tokens.reasoning_output), (6, 12));
    // `input` already includes the cached input: it is never smaller than the cache traffic it holds.
    assert!(tokens.input >= tokens.cache_read + tokens.cache_write);
}
