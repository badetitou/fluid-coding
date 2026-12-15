//! The shared fixture (`fixtures/contracts/cat-timeline.json`), CAT's JSON Schema, and the budget.

use std::time::Instant;

use serde::Deserialize;
use serde_json::Value;

use super::super::model::SessionTrace;
use super::tests::{BASE, attr, session, span, tokens, usd};
use super::{CatOptions, cat_dataset, invariants};

const FIXTURE: &str = include_str!("../../../../../fixtures/contracts/cat-timeline.json");
/// CAT's `docs/data.schema.json` at `@evref-bl/coding-agent-timeline` 0.9.0.
const SCHEMA: &str = include_str!("../../../../../fixtures/contracts/cat-data.schema.v0.9.0.json");

#[derive(Deserialize)]
struct Fixture {
    trace: SessionTrace,
    options: CatOptions,
    expected: Value,
}

fn fixture() -> Fixture {
    serde_json::from_str(FIXTURE).expect("the fixture parses")
}

#[test]
fn fixture_trace_maps_to_the_expected_dataset() {
    let fixture = fixture();
    let data = cat_dataset(&fixture.trace, &fixture.options).expect("maps");
    let actual = serde_json::to_value(&data).expect("json");
    assert_eq!(actual, fixture.expected);
}

#[test]
fn expected_dataset_keeps_the_invariants() {
    invariants::check(&fixture().expected).expect("invariants");
}

#[test]
fn expected_dataset_validates_against_cats_schema() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema parses");
    let validator = jsonschema::validator_for(&schema).expect("schema compiles");
    let errors: Vec<String> = validator
        .iter_errors(&fixture().expected)
        .map(|error| format!("{} at {}", error, error.instance_path))
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
}

/// Rule 5: a 20k-span trace maps in well under a second.
#[test]
fn twenty_thousand_spans_map_within_budget() {
    let mut spans = Vec::new();
    for turn in 0..2_000i64 {
        let chat_id = format!("chat-{turn}");
        let mut chat = span(&chat_id, None, "chat", turn * 1_000, 900);
        chat.tokens = tokens(5_000, 100, 4_000, 200);
        chat.response_model = Some("claude-opus-4-5".into());
        chat.cost = usd(0.01);
        spans.push(chat);
        for call in 0..9i64 {
            let mut tool = span(
                &format!("tool-{turn}-{call}"),
                Some(&chat_id),
                "execute_tool",
                turn * 1_000 + call * 10,
                5,
            );
            if call % 4 == 0 {
                tool.error_type = Some("tool_error".into());
            }
            if call % 3 == 0 {
                attr(&mut tool, "mcp.server", "pharo");
            }
            spans.push(tool);
        }
    }
    assert_eq!(spans.len(), 20_000);
    let trace = SessionTrace {
        sessions: vec![session("s1", "conv")],
        spans,
    };
    let started = Instant::now();
    let data = cat_dataset(&trace, &CatOptions::default()).expect("maps");
    let elapsed = started.elapsed();
    assert_eq!(data.calls.len(), 18_000 * 8);
    assert_eq!(data.t0, BASE / 1000);
    assert!(
        elapsed.as_millis() < 500,
        "mapping 20k spans took {elapsed:?}"
    );
    invariants::check(&serde_json::to_value(&data).expect("json")).expect("invariants");
}
