//! The timeline route serves what `cat_dataset` maps from the trace the sibling routes resolve.

use std::{fs, path::PathBuf};

use axum::{Router, http::StatusCode};
use fluid_core::{
    ChatSession,
    session_graph::{CatOptions, SessionTrace, TraceSpan, cat_dataset},
};
use serde_json::Value;

use super::session_analysis_tests::{get_json, seed_chat, workspace};
use crate::AppState;

const FIXTURE: &str = include_str!("../../../../fixtures/contracts/cat-timeline.json");

fn fixture() -> (SessionTrace, Value) {
    let mut fixture: Value = serde_json::from_str(FIXTURE).expect("fixture");
    let trace = serde_json::from_value(fixture["trace"].take()).expect("trace");
    (trace, fixture["expected"].take())
}

/// A workspace named like the fixture's project, with one stored chat per fixture session.
fn seeded(label: &str, trace: &SessionTrace) -> (AppState, PathBuf) {
    let root = workspace(label);
    fs::create_dir_all(root.join(".fluid-coding")).expect("config dir");
    fs::write(
        root.join(".fluid-coding/project.json"),
        r#"{"version":1,"id":"fluid-coding","name":"fluid-coding","repos":[{"key":"app","path":"."}]}"#,
    )
    .expect("manifest");
    for session in &trace.sessions {
        let Some(conversation) = &session.conversation_id else {
            continue;
        };
        seed_chat(&root, &session.id, "local:1", conversation);
        let path = root.join(format!(".fluid-coding/sessions/{}.json", session.id));
        let mut chat: ChatSession =
            serde_json::from_str(&fs::read_to_string(&path).expect("chat")).expect("parse");
        chat.title = session.title.clone();
        chat.agent = session.agent.clone();
        fs::write(&path, serde_json::to_string(&chat).expect("json")).expect("rewrite");
    }
    (AppState::try_new_in(root.clone()).expect("state"), root)
}

async fn append(state: &AppState, spans: &[TraceSpan]) {
    let store = state.inner.traces.lock().await;
    for span in spans {
        let key = span.conversation_id.clone().expect("conversation");
        store
            .append(&key, std::slice::from_ref(span))
            .expect("append");
    }
}

fn router(state: AppState) -> Router {
    Router::new().nest("/api", crate::routes::api(state))
}

fn ids_of(trace: &SessionTrace) -> String {
    let ids: Vec<&str> = trace.sessions.iter().map(|s| s.id.as_str()).collect();
    ids.join(",")
}

async fn error_code(router: &Router, uri: &str, status: StatusCode) -> Value {
    let (got, body) = get_json(router, uri).await;
    assert_eq!(got, status, "{body}");
    body
}

/// The route answers in the order `parse_ids` gives (sorted), which is not the fixture's order, so
/// the exact comparison is made on the fixture trace put in that order and priced by the app's table
/// (the route derives costs and never reads a stored one). The fixture's own `expected` is held to
/// the order-free facts.
#[tokio::test]
async fn serves_the_dataset_the_fixture_trace_maps_to() {
    let (mut trace, expected) = fixture();
    let (state, root) = seeded("timeline-fixture", &trace);
    // A stored span names its chat as `conversation_id`; the fixture's names the agent's own id.
    let mut stored = trace.spans.clone();
    for span in &mut stored {
        let owner = trace
            .sessions
            .iter()
            .find(|s| s.conversation_id == span.conversation_id)
            .expect("owner");
        span.conversation_id = Some(owner.id.clone());
        span.session_id = owner.conversation_id.clone();
    }
    append(&state, &stored).await;
    let uri = format!("/api/session-analysis/timeline?ids={}", ids_of(&trace));
    let prices = state.inner.prices.clone();
    let (status, mut body) = get_json(&router(state), &uri).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let built = body["built"].take();
    assert!(built.as_str().is_some_and(|v| v.ends_with('Z')), "{built}");

    trace.sessions.sort_by(|a, b| a.id.cmp(&b.id));
    let opts = CatOptions {
        project: "fluid-coding".into(),
        built: None,
    };
    let priced = trace.with_costs(&prices);
    let mut want = serde_json::to_value(cat_dataset(&priced, &opts).expect("maps")).expect("json");
    want["built"] = Value::Null;
    body["built"] = Value::Null;
    assert_eq!(body, want);
    for key in [
        "v",
        "t0",
        "projects",
        "kinds",
        "tools",
        "failClasses",
        "failMsgs",
    ] {
        assert_eq!(body[key], expected[key], "{key}");
    }
    assert_eq!(body["sessions"].as_array().map(Vec::len), Some(2));
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_selection_without_spans_is_no_spans() {
    let (trace, _) = fixture();
    let (state, root) = seeded("timeline-empty", &trace);
    let router = router(state);
    let uri = "/api/session-analysis/timeline?ids=nothing-here";
    let body = error_code(&router, uri, StatusCode::UNPROCESSABLE_ENTITY).await;
    assert_eq!(body["code"], "no_spans");
    let _ = fs::remove_dir_all(root);
}

fn tool_span(id: &str, conversation: &str, start_ms: i64) -> TraceSpan {
    TraceSpan {
        span_id: id.into(),
        trace_id: "t".into(),
        conversation_id: Some(conversation.into()),
        session_id: Some(conversation.into()),
        operation: "execute_tool".into(),
        name: "Bash".into(),
        tool_name: Some("Bash".into()),
        start_ms,
        end_ms: start_ms + 100,
        duration_ms: 100,
        ..Default::default()
    }
}

#[tokio::test]
async fn spans_without_a_real_call_time_are_no_timing() {
    let (trace, _) = fixture();
    let (state, root) = seeded("timeline-no-timing", &trace);
    let mut chat = tool_span("c1", "conv-claude-1", 1_000);
    chat.operation = "chat".into();
    chat.tool_name = None;
    append(&state, &[chat]).await;
    let uri = format!(
        "/api/session-analysis/timeline?ids={}",
        trace.sessions[0].id
    );
    let body = error_code(&router(state), &uri, StatusCode::UNPROCESSABLE_ENTITY).await;
    assert_eq!(body["code"], "no_timing");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_call_beyond_cats_range_is_out_of_range() {
    let (trace, _) = fixture();
    let (state, root) = seeded("timeline-range", &trace);
    let spans = [
        tool_span("a", "conv-claude-1", 1_000),
        tool_span("b", "conv-claude-1", 1_000 + 3_000_000_000_000),
    ];
    append(&state, &spans).await;
    let uri = format!(
        "/api/session-analysis/timeline?ids={}",
        trace.sessions[0].id
    );
    let body = error_code(&router(state), &uri, StatusCode::UNPROCESSABLE_ENTITY).await;
    assert_eq!(body["code"], "out_of_range");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn bad_and_too_many_ids_are_refused() {
    let (trace, _) = fixture();
    let (state, root) = seeded("timeline-bad-ids", &trace);
    let router = router(state);
    let many: Vec<String> = (0..21).map(|n| format!("s{n}")).collect();
    for uri in [
        "/api/session-analysis/timeline?ids=".to_string(),
        "/api/session-analysis/timeline?ids=a/b".to_string(),
        format!("/api/session-analysis/timeline?ids={}", many.join(",")),
    ] {
        error_code(&router, &uri, StatusCode::BAD_REQUEST).await;
    }
    let _ = fs::remove_dir_all(root);
}
