//! Spawn environment that makes each agent export its spans.

use serde_json::json;

use super::tests::batch;
use super::{parse, spans};

#[test]
fn the_fluid_resource_tag_names_the_conversation() {
    let mut value = batch();
    value["resourceSpans"][0]["resource"]["attributes"]
        .as_array_mut()
        .expect("resource attributes")
        .push(json!({ "key": "fluid.conversation.id", "value": { "stringValue": "chat-7" } }));
    let encoded = serde_json::to_vec(&value).expect("encode");
    let mapped = spans(&parse(&encoded).expect("parse"), &Default::default());
    assert_eq!(mapped[0].conversation_id.as_deref(), Some("chat-7"));
    let untagged = spans(
        &parse(&serde_json::to_vec(&batch()).expect("encode")).expect("parse"),
        &Default::default(),
    );
    assert_eq!(untagged[0].conversation_id.as_deref(), Some("chat-1"));
}
