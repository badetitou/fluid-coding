//! Content capture levels: each level keeps only its own attributes (ADR-0085).

use serde_json::json;

use super::{parse, spans};
use crate::settings::{CaptureLevel, CaptureLevels, GeneralSettings};

fn levels(list: &[CaptureLevel]) -> CaptureLevels {
    list.iter().copied().collect()
}

fn keys_for(capture: &CaptureLevels) -> (Vec<String>, bool) {
    let text = |key: &str| json!({"key": key, "value": {"stringValue": "v"}});
    let body = json!({"resourceSpans":[{"scopeSpans":[{"spans":[{"spanId":"ab","attributes":[
        text("gen_ai.input.messages"),
        text("gen_ai.output.messages"),
        text("gen_ai.system_instructions"),
        text("gen_ai.tool.call.arguments"),
        text("gen_ai.tool.call.result"),
        text("gen_ai.request.temperature"),
    ]}]}]}]});
    let request = parse(&serde_json::to_vec(&body).expect("encode")).expect("parse");
    let span = spans(&request, capture).remove(0);
    let keys = span.attributes.into_iter().map(|a| a.key).collect();
    (keys, span.content_ref.is_some())
}

#[test]
fn the_empty_set_keeps_metadata_and_no_content_ref() {
    let (keys, content_ref) = keys_for(&CaptureLevels::new());
    assert_eq!(keys, ["gen_ai.request.temperature"]);
    assert!(!content_ref);
}

#[test]
fn each_level_keeps_only_its_own_attributes() {
    let (keys, content_ref) = keys_for(&levels(&[CaptureLevel::ToolArgs]));
    assert_eq!(
        keys,
        ["gen_ai.request.temperature", "gen_ai.tool.call.arguments"]
    );
    assert!(content_ref);

    let (keys, _) = keys_for(&levels(&[CaptureLevel::Results]));
    assert_eq!(
        keys,
        ["gen_ai.request.temperature", "gen_ai.tool.call.result"]
    );

    let (keys, _) = keys_for(&levels(&[CaptureLevel::Messages]));
    assert_eq!(
        keys,
        [
            "gen_ai.input.messages",
            "gen_ai.output.messages",
            "gen_ai.request.temperature",
            "gen_ai.system_instructions",
        ]
    );
}

#[test]
fn a_legacy_settings_file_maps_the_boolean_to_levels() {
    let on: GeneralSettings =
        serde_json::from_str(r#"{"version":1,"theme":"fluid-dark","captureGenAiContent":true}"#)
            .expect("old file loads");
    let on = crate::settings::model::sanitize(on).expect("valid");
    assert_eq!(on.capture_content.len(), 3);

    let off: GeneralSettings =
        serde_json::from_str(r#"{"version":1,"theme":"fluid-dark","captureGenAiContent":false}"#)
            .expect("old file loads");
    assert!(
        crate::settings::model::sanitize(off)
            .expect("valid")
            .capture_content
            .is_empty()
    );

    let new: GeneralSettings = serde_json::from_str(
        r#"{"version":1,"theme":"fluid-dark","captureContent":["results"],"captureGenAiContent":true}"#,
    )
    .expect("new file loads");
    let new = crate::settings::model::sanitize(new).expect("valid");
    assert_eq!(new.capture_content, levels(&[CaptureLevel::Results]));
    let written = serde_json::to_string(&new).expect("serialize");
    assert!(
        !written.contains("captureGenAiContent"),
        "legacy key is not written back"
    );
}
