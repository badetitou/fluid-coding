//! Rule tests at the lowest layer: one small trace per rule of `docs/contracts/cat-timeline.md`.

use super::super::model::{SessionTrace, SpanAttribute, TokenUsage, TraceSession, TraceSpan};
use super::{CatDataset, CatError, CatOptions, cat_dataset, invariants};
use crate::Cost;

pub(super) const BASE: i64 = 1_796_205_600_000;

pub(super) fn session(id: &str, conversation: &str) -> TraceSession {
    TraceSession {
        id: id.into(),
        title: format!("Title {id}"),
        agent: "claude-code".into(),
        provider: "claude-code".into(),
        conversation_id: Some(conversation.into()),
        start_ms: BASE,
        end_ms: BASE,
    }
}

pub(super) fn span(
    id: &str,
    parent: Option<&str>,
    operation: &str,
    start: i64,
    duration: u64,
) -> TraceSpan {
    TraceSpan {
        span_id: id.into(),
        parent_span_id: parent.map(str::to_string),
        trace_id: "t".into(),
        conversation_id: Some("conv".into()),
        session_id: Some("conv".into()),
        operation: operation.into(),
        name: id.into(),
        start_ms: BASE + start,
        end_ms: BASE + start + i64::try_from(duration).unwrap_or(0),
        duration_ms: duration,
        tool_name: (operation == "execute_tool").then(|| "Bash".to_string()),
        ..Default::default()
    }
}

pub(super) fn tokens(input: u64, output: u64, read: u64, write: u64) -> Option<TokenUsage> {
    Some(TokenUsage {
        input,
        output,
        cache_read: read,
        cache_write: write,
        reasoning_output: 0,
    })
}

pub(super) fn attr(span: &mut TraceSpan, key: &str, value: &str) {
    span.attributes.push(SpanAttribute {
        key: key.into(),
        value: value.into(),
    });
}

pub(super) fn usd(amount: f64) -> Option<Cost> {
    Some(Cost {
        currency: "USD".into(),
        amount,
    })
}

pub(super) fn trace(spans: Vec<TraceSpan>) -> SessionTrace {
    SessionTrace {
        sessions: vec![session("s1", "conv")],
        spans,
    }
}

pub(super) fn opts() -> CatOptions {
    CatOptions {
        project: "demo".into(),
        built: None,
    }
}

/// Checks the invariants of a mapped dataset.
pub(super) fn check(data: &CatDataset) {
    let json = serde_json::to_value(data).expect("serialises");
    invariants::check(&json).expect("invariants hold");
}

/// Maps and checks the invariants on the way, so every test also checks them.
pub(super) fn map(trace: &SessionTrace) -> CatDataset {
    let data = cat_dataset(trace, &opts()).expect("maps");
    check(&data);
    data
}

pub(super) fn one_call(start: i64, duration: u64) -> SessionTrace {
    trace(vec![span("c", None, "execute_tool", start, duration)])
}

#[test]
fn root_fields_and_units() {
    let mut data = trace(vec![span("a", None, "execute_tool", 0, 149)]);
    data.spans.push(span("b", None, "execute_tool", 1_999, 149));
    data.spans.push(span("c", None, "execute_tool", 2_000, 150));
    let out = map(&data);
    assert_eq!(out.v, 2);
    assert_eq!(out.t0, BASE / 1000);
    assert_eq!(out.projects, vec!["demo".to_string()]);
    assert_eq!(out.kinds.len(), 5);
    assert_eq!(out.built, None);
    // start is whole seconds after t0 (floor), duration is tenths of a second (half up).
    assert_eq!(
        out.calls,
        vec![
            0, 1, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 1, 2, 2, 0, 0, 0, 0, 0, 2
        ]
    );
}

#[test]
fn built_is_passed_through() {
    let options = CatOptions {
        project: "p".into(),
        built: Some("2026-12-15T10:00:00Z".into()),
    };
    let out = cat_dataset(&one_call(0, 10), &options).expect("maps");
    check(&out);
    assert_eq!(out.built.as_deref(), Some("2026-12-15T10:00:00Z"));
    let json = serde_json::to_value(&out).expect("json");
    assert_eq!(json["built"], "2026-12-15T10:00:00Z");
}

#[test]
fn no_spans_and_no_timing_are_typed() {
    assert_eq!(cat_dataset(&trace(vec![]), &opts()), Err(CatError::NoSpans));
    let mut orphan = trace(vec![span("c", None, "execute_tool", 0, 1)]);
    orphan.sessions.clear();
    assert_eq!(cat_dataset(&orphan, &opts()), Err(CatError::NoSpans));
    let chat_only = trace(vec![span("a", None, "chat", 0, 10)]);
    assert_eq!(cat_dataset(&chat_only, &opts()), Err(CatError::NoTiming));
    assert_eq!(CatError::NoSpans.code(), "no_spans");
    assert_eq!(CatError::NoTiming.code(), "no_timing");
    assert_eq!(CatError::NoSpans.to_string(), "no spans captured");
}

#[test]
fn only_real_call_times_count() {
    let synthetic = |timing: Option<&str>| {
        let mut call = span("c", None, "execute_tool", 0, 0);
        attr(&mut call, "fluid.source", "transcript");
        if let Some(timing) = timing {
            attr(&mut call, "fluid.timing", timing);
        }
        trace(vec![call])
    };
    assert_eq!(
        cat_dataset(&synthetic(None), &opts()),
        Err(CatError::NoTiming)
    );
    assert_eq!(
        cat_dataset(&synthetic(Some("no-end")), &opts()),
        Err(CatError::NoTiming)
    );
    check(&cat_dataset(&synthetic(Some("recorded")), &opts()).expect("maps"));
}

#[test]
fn out_of_range_times_are_errors() {
    let before_epoch = one_call(-BASE - 5_000, 10);
    let error = cat_dataset(&before_epoch, &opts()).expect_err("negative t0");
    assert_eq!(error.code(), "out_of_range");
    assert!(error.to_string().contains("t0"));

    let mut far = one_call(0, 10);
    far.spans
        .push(span("late", None, "execute_tool", 2_147_483_648_000, 10));
    let error = cat_dataset(&far, &opts()).expect_err("call too far");
    assert!(matches!(error, CatError::OutOfRange { .. }), "{error}");

    let mut wide = one_call(0, 10);
    wide.spans
        .push(span("chat", None, "chat", 200_000_000_000_000, 10));
    assert!(matches!(
        cat_dataset(&wide, &opts()),
        Err(CatError::OutOfRange { .. })
    ));

    let long = one_call(0, u64::MAX);
    assert!(matches!(
        cat_dataset(&long, &opts()),
        Err(CatError::OutOfRange { .. })
    ));
}

#[test]
fn output_is_deterministic() {
    let mut data = trace(vec![
        span("a", None, "chat", 0, 10),
        span("b", Some("a"), "execute_tool", 5, 10),
        span("c", Some("a"), "execute_tool", 5, 10),
    ]);
    data.spans[0].tokens = tokens(10, 5, 0, 0);
    let first = serde_json::to_string(&map(&data)).expect("json");
    for _ in 0..5 {
        assert_eq!(serde_json::to_string(&map(&data)).expect("json"), first);
    }
}
