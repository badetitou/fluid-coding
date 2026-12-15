//! Shape from a real opencode 2.4 run: two steps in the run's session, a `subagent` call, then the
//! child session's own step and calls, whose parents (`Session.prompt`…) were dropped.

use fluid_core::session_graph::{SpanAttribute, TraceSpan};

use super::nest_opencode_subagents;

fn span(
    id: &str,
    parent: Option<&str>,
    session: &str,
    operation: &str,
    start_ms: i64,
) -> TraceSpan {
    TraceSpan {
        span_id: id.into(),
        parent_span_id: parent.map(str::to_string),
        trace_id: "trace".into(),
        conversation_id: Some("chat-1".into()),
        session_id: Some(session.into()),
        operation: operation.into(),
        name: operation.into(),
        agent_name: None,
        provider_name: None,
        start_ms,
        end_ms: start_ms + 100,
        duration_ms: 100,
        tokens: None,
        error_type: None,
        tool_name: None,
        tool_call_id: None,
        content_ref: None,
        attributes: vec![SpanAttribute {
            key: "resource.service.name".into(),
            value: "opencode".into(),
        }],
        ..Default::default()
    }
}

fn call(id: &str, parent: &str, session: &str, tool: &str, start_ms: i64) -> TraceSpan {
    let mut call = span(id, Some(parent), session, "execute_tool", start_ms);
    call.tool_name = Some(tool.into());
    call.tool_call_id = Some(format!("call-{id}"));
    call
}

fn find<'a>(spans: &'a [TraceSpan], id: &str) -> &'a TraceSpan {
    spans.iter().find(|span| span.span_id == id).expect(id)
}

#[test]
fn a_child_session_nests_under_the_subagent_call_that_started_it() {
    let spans = nest_opencode_subagents(vec![
        span("step-1", Some("dropped"), "ses_main", "chat", 1_000),
        call("read", "step-1", "ses_main", "read", 1_050),
        span("step-2", Some("dropped"), "ses_main", "chat", 2_000),
        call("sub", "step-2", "ses_main", "subagent", 2_050),
        span(
            "child-step",
            Some("dropped-too"),
            "ses_child",
            "chat",
            2_060,
        ),
        call("child-shell", "child-step", "ses_child", "shell", 2_500),
        span("step-3", Some("dropped"), "ses_main", "chat", 3_000),
    ]);

    let sub = find(&spans, "sub");
    assert_eq!(sub.operation, "invoke_agent");
    assert_eq!(sub.end_ms, 2_600, "it spans the child's work");
    assert_eq!(
        find(&spans, "child-step").parent_span_id.as_deref(),
        Some("sub")
    );
    assert_eq!(
        find(&spans, "child-shell").parent_span_id.as_deref(),
        Some("child-step")
    );
    assert_eq!(find(&spans, "read").operation, "execute_tool");
    assert_eq!(
        find(&spans, "step-3").parent_span_id.as_deref(),
        Some("dropped")
    );
}

#[test]
fn a_child_with_no_earlier_call_and_other_providers_stay_as_they_are() {
    let lone = vec![
        span("step-1", None, "ses_main", "chat", 1_000),
        span("child-step", None, "ses_child", "chat", 1_500),
    ];
    assert_eq!(nest_opencode_subagents(lone.clone()), lone);
    let mut claude = lone;
    for span in &mut claude {
        span.attributes.clear();
    }
    assert_eq!(nest_opencode_subagents(claude.clone()), claude);
}
