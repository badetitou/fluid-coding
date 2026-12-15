use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use fluid_core::session_graph::TraceSpan;

use super::session_traces::{MAX_SPANS_PER_CONVERSATION, SessionTraceError, SessionTraceStore};

fn workspace() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!("fluid-traces-{nanos}-{}", std::process::id()))
}

fn span(id: &str, conversation: &str, start_ms: i64) -> TraceSpan {
    TraceSpan {
        span_id: id.into(),
        parent_span_id: None,
        trace_id: "trace-1".into(),
        conversation_id: Some(conversation.into()),
        session_id: None,
        operation: "chat".into(),
        name: "chat".into(),
        agent_name: None,
        provider_name: None,
        start_ms,
        end_ms: start_ms + 5,
        duration_ms: 5,
        tokens: None,
        error_type: None,
        tool_name: None,
        tool_call_id: None,
        content_ref: None,
        attributes: Vec::new(),
        ..Default::default()
    }
}

#[test]
fn appends_atomically_and_reads_spans_sorted() {
    let root = workspace();
    let store = SessionTraceStore::new(&root);
    store
        .append(
            "chat-1",
            &[span("b", "chat-1", 20), span("a", "chat-1", 10)],
        )
        .expect("first batch");
    store
        .append("chat-1", &[span("c", "chat-1", 30)])
        .expect("second batch");

    let path = root.join(".fluid-coding/traces/chat-1.jsonl");
    assert!(path.is_file());
    assert!(
        fs::read_dir(path.parent().expect("traces dir"))
            .expect("read dir")
            .all(|entry| !entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp"))
    );

    let spans = store.load_all().expect("load");
    assert_eq!(
        spans
            .iter()
            .map(|span| span.span_id.as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "c"]
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn rejects_traversal_ids_and_sanitizes_external_ids() {
    let root = workspace();
    let store = SessionTraceStore::new(&root);
    assert!(matches!(
        store.append("../secret", &[span("s", "../secret", 1)]),
        Err(SessionTraceError::InvalidId)
    ));
    assert!(!root.join(".fluid-coding/traces/secret.jsonl").exists());
    assert_eq!(super::session_traces::safe_id(" claude/1:2 "), "claude12");
    assert_eq!(super::session_traces::safe_id(""), "");
    assert!(super::session_traces::safe_id(&"x".repeat(120)).len() <= 80);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn caps_spans_per_conversation() {
    let root = workspace();
    let store = SessionTraceStore::new(&root);
    let batch: Vec<TraceSpan> = (0..MAX_SPANS_PER_CONVERSATION + 5)
        .map(|index| span(&format!("s{index}"), "chat-cap", index as i64))
        .collect();
    store.append("chat-cap", &batch).expect("append capped");
    assert_eq!(
        store.load_all().expect("load").len(),
        MAX_SPANS_PER_CONVERSATION
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn reads_a_file_larger_than_the_old_8_mib_cap() {
    let root = workspace();
    let traces = root.join(".fluid-coding/traces");
    fs::create_dir_all(&traces).expect("traces dir");
    let line = serde_json::to_string(&span("big", "chat-big", 1)).expect("encode");
    let target = 9 * 1024 * 1024;
    let mut text = String::new();
    while text.len() < target {
        text.push_str(&line);
        text.push('\n');
    }
    fs::write(traces.join("chat-big.jsonl"), &text).expect("write big file");

    let store = SessionTraceStore::new(&root);
    assert_eq!(
        store.load_all().expect("load big file").len(),
        text.lines().count()
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn append_keeps_the_newest_spans_that_fit_the_byte_budget() {
    let spans: Vec<TraceSpan> = (0..5)
        .map(|index| span(&format!("s{index}"), "chat-budget", index))
        .collect();
    let one_line = super::session_traces::encode_newest(&spans[..1], u64::MAX)
        .expect("encode one")
        .len() as u64;
    let encoded =
        super::session_traces::encode_newest(&spans, one_line * 2).expect("encode budget");
    let ids: Vec<String> = encoded
        .lines()
        .map(|line| {
            serde_json::from_str::<TraceSpan>(line)
                .expect("line")
                .span_id
        })
        .collect();
    assert_eq!(ids, ["s3", "s4"]);
}

#[test]
fn a_missing_store_reads_as_empty_without_creating_files() {
    let root: PathBuf = workspace();
    let store = SessionTraceStore::new(&root);
    assert!(store.load_all().expect("empty").is_empty());
    assert!(!Path::new(&root).exists());
}

#[test]
fn stored_trace_lines_carry_no_cost() {
    let root = workspace();
    let store = SessionTraceStore::new(&root);
    let mut priced = span("a", "chat-1", 10);
    priced.response_model = Some("claude-sonnet-5-5".into());
    priced.tokens = Some(fluid_core::session_graph::TokenUsage {
        input: 1000,
        output: 1000,
        ..Default::default()
    });
    store.append("chat-1", &[priced]).expect("append");
    let stored = fs::read_to_string(root.join(".fluid-coding/traces/chat-1.jsonl")).expect("read");
    assert!(!stored.contains("cost"), "{stored}");
    fs::remove_dir_all(root).expect("cleanup");
}
