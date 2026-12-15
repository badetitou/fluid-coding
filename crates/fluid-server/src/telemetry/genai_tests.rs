use serde_json::{Value, json};

use super::{parse, spans};

fn string(key: &str, value: &str) -> Value {
    json!({ "key": key, "value": { "stringValue": value } })
}

fn one_span(attributes: Vec<Value>) -> fluid_core::session_graph::TraceSpan {
    let body = json!({ "resourceSpans": [{ "scopeSpans": [{ "spans": [{
        "traceId": "0af7651916cd43dd8448eb211c80319c",
        "spanId": "b7ad6b7169203331",
        "name": "chat",
        "attributes": attributes,
    }] }] }] });
    let request = parse(&serde_json::to_vec(&body).expect("encode")).expect("parse");
    spans(&request, false).remove(0)
}

#[test]
fn maps_genai_fields_without_duplicating_them_in_attributes() {
    let span = one_span(vec![
        string("gen_ai.agent.id", "agent-1"),
        string("gen_ai.agent.version", "2.0"),
        string("gen_ai.agent.description", "Reviewer"),
        string("gen_ai.request.model", "gpt-x"),
        string("gen_ai.response.model", "gpt-x-0101"),
        json!({ "key": "gen_ai.response.finish_reasons", "value": { "arrayValue": { "values": [
            { "stringValue": "stop" }, { "stringValue": "length" }
        ] } } }),
        string("gen_ai.tool.type", "function"),
        string("gen_ai.skill.name", "review"),
        string("gen_ai.skill.source.uri", "file:///skills/review"),
        string("custom.key", "kept"),
    ]);
    assert_eq!(span.agent_id.as_deref(), Some("agent-1"));
    assert_eq!(span.agent_version.as_deref(), Some("2.0"));
    assert_eq!(span.agent_description.as_deref(), Some("Reviewer"));
    assert_eq!(span.request_model.as_deref(), Some("gpt-x"));
    assert_eq!(span.response_model.as_deref(), Some("gpt-x-0101"));
    assert_eq!(span.finish_reasons, ["stop", "length"]);
    assert_eq!(span.tool_type.as_deref(), Some("function"));
    assert_eq!(span.skill_name.as_deref(), Some("review"));
    assert_eq!(
        span.skill_source_uri.as_deref(),
        Some("file:///skills/review")
    );
    let keys: Vec<_> = span.attributes.iter().map(|a| a.key.as_str()).collect();
    assert_eq!(keys, ["custom.key"]);
}

#[test]
fn absent_genai_fields_stay_empty_and_a_lone_finish_reason_string_is_accepted() {
    let bare = one_span(vec![]);
    assert!(bare.agent_id.is_none() && bare.request_model.is_none());
    assert!(bare.finish_reasons.is_empty());
    let lone = one_span(vec![string("gen_ai.response.finish_reasons", "stop")]);
    assert_eq!(lone.finish_reasons, ["stop"]);
}

#[test]
fn conversation_id_is_always_set() {
    let provider = one_span(vec![string("gen_ai.conversation.id", "conv-9")]);
    assert_eq!(provider.conversation_id.as_deref(), Some("conv-9"));
    let fluid = one_span(vec![string("fluid.conversation.id", "chat-3")]);
    assert_eq!(fluid.conversation_id.as_deref(), Some("chat-3"));
    let none = one_span(vec![]);
    assert!(none.conversation_id.is_some());
}
