//! The timeline route serves what `cat_dataset` maps from the trace the sibling routes resolve.

use std::{fs, path::PathBuf};

use axum::{Router, http::StatusCode};
use fluid_core::{
    ChatSession,
    session_graph::{SessionTrace, TraceSpan},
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
    seeded_as(label, "fluid-coding", trace)
}

fn seeded_as(label: &str, name: &str, trace: &SessionTrace) -> (AppState, PathBuf) {
    let root = workspace(label);
    fs::create_dir_all(root.join(".fluid-coding")).expect("config dir");
    fs::write(
        root.join(".fluid-coding/project.json"),
        format!(
            r#"{{"version":1,"id":"fluid-coding","name":"{name}","repos":[{{"key":"app","path":"."}}]}}"#
        ),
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
    fs::create_dir_all(root.join(".fluid")).expect("fluid dir");
    fs::write(
        root.join(".fluid/prices.json"),
        r#"{"currency":"USD","models":[
            {"name":"claude-opus-4-5","rates":{"input":5,"output":25,"cacheRead":0.5}},
            {"name":"claude-haiku-4-5","rates":{"input":1,"output":5,"cacheRead":0.1}}]}"#,
    )
    .expect("prices");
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

/// Puts a dataset's sessions in the order of `reference` (matched on `uid`), rewriting every
/// session index (`prompts[].s`, `calls` column 3, `requests` column 1, `agents` column 0), and
/// blanks the cost fields: the route sorts ids (`parse_ids`) and prices from the app's table, the
/// fixture lists sessions in trace order with its own prices. Everything else is left untouched.
fn normalised(mut dataset: Value, reference: &Value) -> Value {
    let uids = |v: &Value| -> Vec<Value> {
        v["sessions"]
            .as_array()
            .expect("sessions")
            .iter()
            .map(|s| s["uid"].clone())
            .collect()
    };
    let (have, want) = (uids(&dataset), uids(reference));
    let map: Vec<u64> = have
        .iter()
        .map(|uid| want.iter().position(|w| w == uid).expect("same sessions") as u64)
        .collect();
    let remap = |v: &mut Value| *v = Value::from(map[v.as_u64().expect("index") as usize]);
    let old = dataset["sessions"].take();
    let mut sessions = vec![Value::Null; map.len()];
    for (i, mut session) in old
        .as_array()
        .expect("sessions")
        .iter()
        .cloned()
        .enumerate()
    {
        session["cost"] = Value::Null;
        sessions[map[i] as usize] = session;
    }
    dataset["sessions"] = Value::Array(sessions);
    for prompt in dataset["prompts"].as_array_mut().expect("prompts") {
        remap(&mut prompt["s"]);
        prompt["c"] = Value::Null;
    }
    for call in dataset["calls"]
        .as_array_mut()
        .expect("calls")
        .chunks_mut(8)
    {
        remap(&mut call[3]);
    }
    for request in dataset["requests"].as_array_mut().expect("requests") {
        remap(&mut request[1]);
        request[7] = Value::Null;
    }
    for agent in dataset["agents"].as_array_mut().expect("agents") {
        remap(&mut agent[0]);
    }
    for request in dataset["agentRequests"]
        .as_array_mut()
        .expect("agent requests")
    {
        request[7] = Value::Null;
    }
    dataset["built"] = Value::Null;
    dataset
}

/// The route's dataset equals the fixture's `expected` as a whole, once session order and prices
/// (which the route derives from the app's table and never reads from a trace) are normalised.
/// The costs the route derives from the price table, which `seeded_as` pins to a known override
/// (opus 5/25/0.5 and haiku 1/5/0.1 per million tokens; input counts cached tokens): a wrong table, a dropped or a zeroed cost
/// fails here, before `normalised` blanks them to compare the rest against the fixture.
fn assert_served_costs(body: &Value) {
    let close = |got: &Value, want: f64| {
        let got = got.as_f64().unwrap_or(f64::NAN);
        assert!((got - want).abs() < 1e-9, "cost {got}, want {want}");
    };
    let requests = body["requests"].as_array().expect("requests");
    // [t, session, tool, input, output, cacheRead, cacheWrite, cost]
    close(&requests[0][7], 0.0345);
    close(&requests[1][7], 0.0095);
    // Codex's turn names no model, so it is unpriced (null), never zero.
    assert!(requests[2][7].is_null(), "{}", requests[2]);
    close(&requests[3][7], 0.00015);
    let sessions = body["sessions"].as_array().expect("sessions");
    let claude = sessions.iter().find(|s| s["entry"] == "claude-code");
    let claude = claude.expect("claude session");
    assert!(claude["cost"].as_f64().is_some_and(|c| c > 0.0), "{claude}");
    // The sub-agent's model (sonnet) is not in the pinned table.
    assert!(body["agentRequests"][0][7].is_null());
}

#[tokio::test]
async fn serves_the_dataset_the_fixture_trace_maps_to() {
    let (trace, expected) = fixture();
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
    let before = crate::time::iso_at(crate::time::now_unix());
    let (status, mut body) = get_json(&router(state), &uri).await;
    let after = crate::time::iso_at(crate::time::now_unix());
    assert_eq!(status, StatusCode::OK, "{body}");
    let built = body["built"].take();
    let built = built.as_str().expect("built is a string");
    // `YYYY-MM-DDTHH:MM:SSZ`: fixed width, so it compares as text, and the server clock is in range.
    assert_eq!(built.len(), 20, "{built}");
    assert!(
        built.ends_with('Z') && built.as_bytes()[10] == b'T',
        "{built}"
    );
    assert!(
        before.as_str() <= built && built <= after.as_str(),
        "{before} {built} {after}"
    );
    assert_served_costs(&body);

    assert_eq!(
        normalised(body, &expected),
        normalised(expected.clone(), &expected)
    );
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
        let body = error_code(&router, &uri, StatusCode::BAD_REQUEST).await;
        assert!(body["error"].is_string(), "{uri}: {body}");
        assert!(body.get("code").is_none_or(Value::is_null), "{uri}: {body}");
    }
    // No `ids` key at all is axum's query rejection: a 400 whose body names the missing field.
    let body = error_code(
        &router,
        "/api/session-analysis/timeline",
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert!(body.to_string().contains("ids"), "{body}");
    // The upper boundary: 20 ids pass validation and reach the analysis (no spans, not a 400).
    let twenty: Vec<String> = (0..20).map(|n| format!("s{n}")).collect();
    let uri = format!("/api/session-analysis/timeline?ids={}", twenty.join(","));
    let body = error_code(&router, &uri, StatusCode::UNPROCESSABLE_ENTITY).await;
    assert_eq!(body["code"], "no_spans");
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_project_name_comes_from_the_active_project() {
    let (trace, _) = fixture();
    let (state, root) = seeded_as("timeline-name", "Other Project", &trace);
    let spans = [tool_span("a", "conv-claude-1", 1_000)];
    append(&state, &spans).await;
    let uri = format!(
        "/api/session-analysis/timeline?ids={}",
        trace.sessions[0].id
    );
    let (status, body) = get_json(&router(state), &uri).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["projects"], serde_json::json!(["Other Project"]));
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn no_active_project_is_refused_not_served_with_an_empty_name() {
    let root = workspace("timeline-no-project");
    fs::create_dir_all(&root).expect("root");
    let state = AppState::try_new_in(root.clone()).expect("state");
    state.inner.projects.write().await.clear_active();
    let (status, body) = get_json(&router(state), "/api/session-analysis/timeline?ids=a").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|m| m.contains("no active project")),
        "{body}"
    );
    let _ = fs::remove_dir_all(root);
}
