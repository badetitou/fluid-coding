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
    spans(&request, &Default::default()).remove(0)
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

fn int(key: &str, value: u64) -> Value {
    json!({ "key": key, "value": { "intValue": value } })
}

#[test]
fn maps_cache_write_and_reasoning_tokens_and_keeps_input_as_reported() {
    // Claude Code and OpenCode export OTel `gen_ai.usage.input_tokens`, which already includes the
    // cached input, so the adapter keeps `input` as reported and never adds cache counts to it.
    let span = one_span(vec![
        int("gen_ai.usage.input_tokens", 100),
        int("gen_ai.usage.output_tokens", 20),
        int("gen_ai.usage.cache_read.input_tokens", 60),
        int("gen_ai.usage.cache_creation.input_tokens", 30),
        int("gen_ai.usage.reasoning.output_tokens", 8),
    ]);
    let tokens = span.tokens.expect("tokens");
    assert_eq!(
        (tokens.input, tokens.output, tokens.cache_read),
        (100, 20, 60)
    );
    assert_eq!((tokens.cache_write, tokens.reasoning_output), (30, 8));
    assert!(tokens.input >= tokens.cache_read + tokens.cache_write);
    assert!(
        span.attributes
            .iter()
            .all(|attribute| !attribute.key.contains("usage.")),
        "mapped usage keys are not duplicated in attributes"
    );
}

#[test]
fn a_span_with_only_the_new_counts_still_has_tokens_and_absent_ones_are_zero() {
    let only_write = one_span(vec![int("gen_ai.usage.cache_creation.input_tokens", 5)]);
    let tokens = only_write.tokens.expect("tokens");
    assert_eq!(
        (tokens.input, tokens.cache_write, tokens.reasoning_output),
        (0, 5, 0)
    );
    assert!(one_span(vec![string("custom.key", "x")]).tokens.is_none());
}

#[test]
fn ingestion_never_sets_a_cost_even_for_a_priced_model() {
    let span = one_span(vec![
        string("gen_ai.response.model", "claude-sonnet-5-5"),
        json!({ "key": "gen_ai.usage.input_tokens", "value": { "intValue": "1000" } }),
        string("fluid.cost.usd", "1.0"),
    ]);
    assert!(span.cost.is_none());
}
