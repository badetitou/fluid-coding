//! Spawn environment and per-provider flags that make each agent CLI export its spans.

use serde_json::json;

use super::tests::batch;
use super::{RunTelemetry, parse, spans};
use crate::settings::GeneralSettings;

#[test]
fn the_fluid_resource_tag_names_the_conversation() {
    let mut value = batch();
    value["resourceSpans"][0]["resource"]["attributes"]
        .as_array_mut()
        .expect("resource attributes")
        .push(json!({ "key": "fluid.conversation.id", "value": { "stringValue": "chat-7" } }));
    let encoded = serde_json::to_vec(&value).expect("encode");
    let mapped = spans(&parse(&encoded).expect("parse"), false);
    assert_eq!(mapped[0].conversation_id.as_deref(), Some("chat-7"));
    let untagged = spans(
        &parse(&serde_json::to_vec(&batch()).expect("encode")).expect("parse"),
        false,
    );
    assert_eq!(untagged[0].conversation_id.as_deref(), Some("chat-1"));
}

#[test]
fn traced_runs_get_the_flags_that_make_their_cli_export() {
    let argv = |text: &str| {
        text.split_whitespace()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let on = RunTelemetry::new(
        &GeneralSettings {
            session_tracing: true,
            ..GeneralSettings::default()
        },
        4310,
        "chat-1",
    );
    assert_eq!(
        on.args("opencode", &argv("opencode run -m x --format json")),
        argv("opencode run --standalone -m x --format json")
    );
    assert_eq!(
        on.args("opencode", &argv("opencode run --server http://h")),
        argv("opencode run --server http://h")
    );
    assert_eq!(
        on.args("ollama", &argv("ollama run qwen")),
        argv("ollama run --verbose qwen")
    );
    assert_eq!(on.args("claude", &argv("claude -p")), argv("claude -p"));
    let off = RunTelemetry::disabled();
    assert_eq!(
        off.args("opencode", &argv("opencode run")),
        argv("opencode run")
    );
}
