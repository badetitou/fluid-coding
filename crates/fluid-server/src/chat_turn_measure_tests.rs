use super::*;
use fluid_core::{AgentRequest, AgentResponse, TrustMode};

fn request() -> AgentRequest {
    AgentRequest {
        model: Some("claude-sonnet-5-5".into()),
        attachments: Vec::new(),
        conversation_id: Some("chat-1".into()),
        task_key: "local:1".into(),
        prompt: "Prompt".into(),
        trust: TrustMode::Task,
        files: Vec::new(),
        brief: None,
    }
}

fn response() -> AgentResponse {
    AgentResponse {
        agent: "fake".into(),
        session: "agent-1".into(),
        messages: vec!["done".into()],
        patches: Vec::new(),
        narrative: None,
    }
}

fn store() -> (ChatSessionStore, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!(
        "fluid-measure-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    (ChatSessionStore::new(&root), root)
}

#[test]
fn a_settled_turn_carries_usage_times_and_model() {
    let (store, root) = store();
    store
        .start_run("chat-1", "fake", &request(), "2026-12-01T10:00:00Z")
        .expect("start");
    store
        .record(
            "chat-1",
            "fake",
            &request(),
            &response(),
            "2026-12-01T10:01:00Z",
        )
        .expect("settle");
    let usage = TokenUsage {
        input: 10,
        output: 4,
        cache_read: 2,
        ..Default::default()
    };
    store
        .set_turn_measure(
            "chat-1",
            Some(usage.clone()),
            "2026-12-01T10:00:00Z",
            "2026-12-01T10:01:00Z",
        )
        .expect("measure");
    let turn = store.get("chat-1").expect("get").turns.remove(0);
    assert_eq!(turn.usage, Some(usage));
    assert_eq!(turn.started_at.as_deref(), Some("2026-12-01T10:00:00Z"));
    assert_eq!(turn.ended_at.as_deref(), Some("2026-12-01T10:01:00Z"));
    assert_eq!(turn.model.as_deref(), Some("claude-sonnet-5-5"));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn no_reported_usage_stays_absent_and_a_pending_turn_is_untouched() {
    let (store, root) = store();
    store
        .start_run("chat-1", "fake", &request(), "2026-12-01T10:00:00Z")
        .expect("start");
    store
        .set_turn_measure("chat-1", None, "a", "b")
        .expect("pending is skipped");
    assert_eq!(store.get("chat-1").expect("get").turns[0].ended_at, None);
    store
        .fail("chat-1", "boom", "2026-12-01T10:02:00Z")
        .expect("fail");
    store
        .set_turn_measure(
            "chat-1",
            None,
            "2026-12-01T10:00:00Z",
            "2026-12-01T10:02:00Z",
        )
        .expect("measure");
    let turn = store.get("chat-1").expect("get").turns.remove(0);
    assert_eq!(turn.usage, None);
    assert_eq!(turn.ended_at.as_deref(), Some("2026-12-01T10:02:00Z"));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn a_session_file_without_the_new_fields_still_loads() {
    let (store, root) = store();
    std::fs::create_dir_all(&root).ok();
    store
        .start_run("chat-1", "fake", &request(), "2026-12-01T10:00:00Z")
        .expect("start");
    let path = store.path("chat-1").expect("path");
    let mut value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
    for turn in value["turns"].as_array_mut().expect("turns") {
        let turn = turn.as_object_mut().expect("turn");
        for key in ["usage", "startedAt", "endedAt", "model"] {
            turn.remove(key);
        }
    }
    std::fs::write(&path, value.to_string()).expect("write");
    let turn = store.get("chat-1").expect("old file loads").turns.remove(0);
    assert_eq!(
        (turn.usage, turn.started_at, turn.ended_at),
        (None, None, None)
    );
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn a_turn_started_after_settling_leaves_its_predecessor_measures() {
    let (store, root) = store();
    store
        .start_run("chat-1", "fake", &request(), "2026-12-01T10:00:00Z")
        .expect("start");
    store
        .record(
            "chat-1",
            "fake",
            &request(),
            &response(),
            "2026-12-01T10:01:00Z",
        )
        .expect("settle");
    let usage = TokenUsage {
        input: 1,
        output: 1,
        cache_read: 0,
        ..Default::default()
    };
    store
        .set_turn_measure(
            "chat-1",
            Some(usage.clone()),
            "2026-12-01T10:00:00Z",
            "2026-12-01T10:01:00Z",
        )
        .expect("measure");
    store
        .start_run("chat-1", "fake", &request(), "2026-12-01T10:02:00Z")
        .expect("next turn");
    store
        .set_turn_measure("chat-1", None, "x", "y")
        .expect("pending turn skipped");
    let turns = store.get("chat-1").expect("get").turns;
    assert_eq!(turns[0].usage, Some(usage));
    assert_eq!(turns[0].ended_at.as_deref(), Some("2026-12-01T10:01:00Z"));
    assert_eq!(turns[1].ended_at, None);
    std::fs::remove_dir_all(root).ok();
}
