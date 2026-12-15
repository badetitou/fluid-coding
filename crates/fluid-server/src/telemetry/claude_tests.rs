//! The shape below is a real Claude Code 2.1 export (a Read, then an Agent call whose sub-agent
//! reads too), reduced to the fields the adapter reads.

use fluid_core::session_graph::{SpanAttribute, TraceSpan};

use super::claude::adapt_claude;

fn span(id: &str, parent: Option<&str>, name: &str, operation: &str) -> TraceSpan {
    TraceSpan {
        span_id: id.into(),
        parent_span_id: parent.map(str::to_string),
        trace_id: "trace".into(),
        conversation_id: Some("chat-1".into()),
        session_id: Some("claude-session".into()),
        operation: operation.into(),
        name: name.into(),
        agent_name: None,
        provider_name: Some("anthropic".into()),
        start_ms: 0,
        end_ms: 0,
        duration_ms: 0,
        tokens: None,
        error_type: None,
        tool_name: None,
        tool_call_id: None,
        content_ref: None,
        attributes: vec![
            SpanAttribute {
                key: "gen_ai.request.model".into(),
                value: "claude-haiku-5-5".into(),
            },
            SpanAttribute {
                key: "resource.service.name".into(),
                value: "claude-code".into(),
            },
        ],
        ..Default::default()
    }
}

fn tool(id: &str, parent: &str, name: &str, call: &str) -> TraceSpan {
    let mut tool = span(id, Some(parent), "claude_code.tool", "execute_tool");
    tool.tool_name = Some(name.into());
    tool.tool_call_id = Some(call.into());
    tool
}

fn export() -> Vec<TraceSpan> {
    vec![
        span(
            "interaction",
            None,
            "claude_code.interaction",
            "invoke_agent",
        ),
        span(
            "llm-1",
            Some("interaction"),
            "claude_code.llm_request",
            "chat",
        ),
        tool("read", "interaction", "Read", "toolu_read"),
        span(
            "read-wait",
            Some("read"),
            "claude_code.tool.blocked_on_user",
            "claude_code.tool.blocked_on_user",
        ),
        span(
            "read-exec",
            Some("read"),
            "claude_code.tool.execution",
            "claude_code.tool.execution",
        ),
        tool("agent", "interaction", "Agent", "toolu_agent"),
        span(
            "agent-exec",
            Some("agent"),
            "claude_code.tool.execution",
            "claude_code.tool.execution",
        ),
        span(
            "sub-llm",
            Some("agent-exec"),
            "claude_code.llm_request",
            "chat",
        ),
        tool("sub-read", "agent-exec", "Read", "toolu_sub"),
        span(
            "sub-read-exec",
            Some("sub-read"),
            "claude_code.tool.execution",
            "claude_code.tool.execution",
        ),
        span(
            "llm-2",
            Some("interaction"),
            "claude_code.llm_request",
            "chat",
        ),
    ]
}

fn find<'a>(spans: &'a [TraceSpan], id: &str) -> Option<&'a TraceSpan> {
    spans.iter().find(|span| span.span_id == id)
}

#[test]
fn claude_tools_turns_and_subagents_map_to_the_graph_subset() {
    let spans = adapt_claude(export());
    let ids: Vec<&str> = spans.iter().map(|span| span.span_id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "llm-1",
            "read",
            "agent-exec",
            "sub-llm",
            "sub-read",
            "llm-2"
        ]
    );

    let llm = find(&spans, "llm-1").expect("llm");
    assert_eq!(llm.parent_span_id, None, "the interaction is gone");
    assert_eq!(llm.name, "LLM · claude-haiku-5-5");
    assert_eq!(
        find(&spans, "read").and_then(|s| s.parent_span_id.clone()),
        None
    );

    let agent = find(&spans, "agent-exec").expect("sub-agent");
    assert_eq!(agent.operation, "invoke_agent");
    assert_eq!(agent.name, "Agent");
    assert_eq!(agent.tool_call_id.as_deref(), Some("toolu_agent"));
    assert_eq!(
        agent.parent_span_id, None,
        "it takes the Agent call's place"
    );
    let inner = find(&spans, "sub-read").expect("sub-agent call");
    assert_eq!(inner.parent_span_id.as_deref(), Some("agent-exec"));
}

#[test]
fn other_providers_pass_through_untouched() {
    let mut other = export();
    for span in &mut other {
        span.attributes.clear();
    }
    assert_eq!(adapt_claude(other.clone()), other);
}
