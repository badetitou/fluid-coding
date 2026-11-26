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
fn a_missing_store_reads_as_empty_without_creating_files() {
    let root: PathBuf = workspace();
    let store = SessionTraceStore::new(&root);
    assert!(store.load_all().expect("empty").is_empty());
    assert!(!Path::new(&root).exists());
}
