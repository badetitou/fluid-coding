//! The run against a fake opencode server: real request shapes, a scripted event stream, no
//! process. The process side (`serve`) is covered by the manual dogfood run in ADR-0042.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::header,
    response::IntoResponse,
    routing::{get, post},
};
use fluid_core::{AgentEvent, AgentProgress, AgentRequest, ToolStatus, TrustMode};
use serde_json::{Value, json};

use super::*;
use crate::telemetry::RunTelemetry;

const SHELL_RUN: &str = include_str!("../../../../fixtures/opencode-live/shell-run.jsonl");
const SUBAGENT_RUN: &str = include_str!("../../../../fixtures/opencode-live/subagent-run.jsonl");
const PASSWORD: &str = "test-password";
/// Short enough for tests; production waits `IDLE_GRACE`.
const GRACE: Duration = Duration::from_millis(50);

#[derive(Clone)]
struct Fake {
    session: String,
    sse: Arc<String>,
    prompts: Arc<Mutex<Vec<Value>>>,
    sessions: Arc<Mutex<Vec<Value>>>,
    replies: Arc<Mutex<Vec<(String, String)>>>,
}

async fn events(State(fake): State<Fake>) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/event-stream")],
        fake.sse.as_str().to_string(),
    )
}

async fn create(State(fake): State<Fake>, Json(body): Json<Value>) -> Json<Value> {
    fake.sessions.lock().expect("lock").push(body);
    Json(json!({ "data": { "id": fake.session } }))
}

async fn prompt(State(fake): State<Fake>, Path(_session): Path<String>, Json(body): Json<Value>) {
    fake.prompts.lock().expect("lock").push(body);
}

async fn reply(
    State(fake): State<Fake>,
    Path((_session, permission)): Path<(String, String)>,
    Json(body): Json<Value>,
) {
    let decision = body["decision"].as_str().unwrap_or_default().to_string();
    fake.replies
        .lock()
        .expect("lock")
        .push((permission, decision));
}

/// Starts a fake server that replays `lines` as its event stream, and returns its address.
async fn fake_server(lines: &[&str], session: &str) -> (String, Fake) {
    let sse: String = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| format!("data: {line}\n\n"))
        .collect();
    let fake = Fake {
        session: session.to_string(),
        sse: Arc::new(sse),
        prompts: Arc::default(),
        sessions: Arc::default(),
        replies: Arc::default(),
    };
    let app = Router::new()
        .route("/api/event", get(events))
        .route("/api/session", post(create))
        .route("/api/session/{session}/prompt", post(prompt))
        .route(
            "/api/session/{session}/permission/{permission}/reply",
            post(reply),
        )
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move { axum::serve(listener, app).await });
    (format!("http://{address}"), fake)
}

fn fixture_lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

fn root_session(lines: &[&str]) -> String {
    lines
        .iter()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|event| event["type"] == "session.created")
        .and_then(|event| event["data"]["sessionID"].as_str().map(str::to_string))
        .expect("fixture has a root session")
}

pub(super) fn config() -> CliConfig {
    CliConfig {
        plugin_id: "opencode".into(),
        provider_id: "opencode".into(),
        label: "opencode CLI".into(),
        command: "opencode run -m provider/model#fast --agent build".into(),
        cwd: None,
        telemetry: RunTelemetry::disabled(),
    }
}

pub(super) fn request(trust: TrustMode) -> AgentRequest {
    AgentRequest {
        model: None,
        attachments: Vec::new(),
        conversation_id: None,
        task_key: "local:1".into(),
        prompt: "Count the files".into(),
        trust,
        files: Vec::new(),
        brief: None,
    }
}

#[derive(Default)]
pub(super) struct Collect(pub(super) Mutex<Vec<AgentEvent>>);

impl AgentProgress for Collect {
    fn emit(&self, event: AgentEvent) {
        self.0.lock().expect("lock").push(event);
    }
}

async fn drive_with(
    base: &str,
    trust: TrustMode,
    access: Access,
    progress: &Collect,
) -> Result<String, PluginError> {
    drive(
        base,
        PASSWORD,
        &request(trust),
        &config(),
        access,
        Some(progress),
        GRACE,
    )
    .await
}

#[tokio::test]
async fn a_shell_run_streams_its_tool_call_and_answers() {
    let lines = fixture_lines(SHELL_RUN);
    let (base, fake) = fake_server(&lines, &root_session(&lines)).await;
    let progress = Collect::default();
    let answer = drive_with(&base, TrustMode::Propose, Access::ReadOnly, &progress)
        .await
        .expect("run finishes");
    assert_eq!(answer, "done");
    let events = progress.0.lock().expect("lock");
    assert!(events.iter().any(|event| matches!(
        event,
        AgentEvent::ToolStarted(tool) if tool.name == "shell" && tool.summary == "sleep 6"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        AgentEvent::ToolFinished {
            status: ToolStatus::Done,
            ..
        }
    )));
    let prompts = fake.prompts.lock().expect("lock");
    assert_eq!(prompts.len(), 1);
    assert!(
        prompts[0]["text"]
            .as_str()
            .unwrap_or_default()
            .contains("Count the files")
    );
    let sessions = fake.sessions.lock().expect("lock");
    assert_eq!(sessions[0]["agent"], "build");
    assert_eq!(
        sessions[0]["model"],
        json!({ "id": "model", "providerID": "provider", "variant": "fast" })
    );
}

#[tokio::test]
async fn a_sub_agent_run_waits_for_its_result_and_nests_its_calls() {
    let lines = fixture_lines(SUBAGENT_RUN);
    let (base, _fake) = fake_server(&lines, &root_session(&lines)).await;
    let progress = Collect::default();
    let answer = drive_with(&base, TrustMode::Auto, Access::EditAndRun, &progress)
        .await
        .expect("run finishes after the sub-agent");
    // The parent's answer is its text before the sub-agent, then the result it wakes up to write.
    assert!(answer.ends_with("13"), "{answer}");
    let events = progress.0.lock().expect("lock");
    assert!(events.iter().any(|event| matches!(
        event,
        AgentEvent::Nested { parent, .. } if parent == "call_61e7ea788b1240e893ca57f2"
    )));
}

#[tokio::test]
async fn a_permission_is_rejected_unless_the_run_may_edit() {
    let session = "ses_perm";
    let asked =
        json!({"type":"session.execution.started","data":{"sessionID":session}}).to_string();
    let permission = json!({"type":"permission.asked","data":{"id":"per_1","sessionID":session,"action":"bash"}}).to_string();
    let ended =
        json!({"type":"session.execution.succeeded","data":{"sessionID":session}}).to_string();
    let lines = [asked.as_str(), permission.as_str(), ended.as_str()];

    let (base, fake) = fake_server(&lines, session).await;
    drive_with(
        &base,
        TrustMode::Propose,
        Access::ReadOnly,
        &Collect::default(),
    )
    .await
    .expect("run finishes");
    assert_eq!(
        fake.replies.lock().expect("lock").as_slice(),
        [("per_1".to_string(), "reject".to_string())]
    );

    let (base, fake) = fake_server(&lines, session).await;
    drive_with(
        &base,
        TrustMode::Auto,
        Access::EditAndRun,
        &Collect::default(),
    )
    .await
    .expect("run finishes");
    assert_eq!(
        fake.replies.lock().expect("lock").as_slice(),
        [("per_1".to_string(), "once".to_string())]
    );
}

#[tokio::test]
async fn a_failed_root_run_reports_its_message() {
    let session = "ses_fail";
    let started =
        json!({"type":"session.execution.started","data":{"sessionID":session}}).to_string();
    let failed = json!({"type":"session.execution.failed","data":{"sessionID":session,"error":{"message":"quota exceeded"}}}).to_string();
    let (base, _fake) = fake_server(&[started.as_str(), failed.as_str()], session).await;
    let error = drive_with(
        &base,
        TrustMode::Propose,
        Access::ReadOnly,
        &Collect::default(),
    )
    .await
    .expect_err("the run failed");
    assert!(error.to_string().contains("quota exceeded"), "{error}");
}

#[tokio::test]
async fn a_stream_that_ends_before_the_run_is_an_error() {
    // No event at all: the run never started, so the closed stream is not a finish.
    let (base, _fake) = fake_server(&[], "ses_short").await;
    let error = drive_with(
        &base,
        TrustMode::Propose,
        Access::ReadOnly,
        &Collect::default(),
    )
    .await
    .expect_err("no run");
    assert!(
        error.to_string().contains("ended before the run finished"),
        "{error}"
    );
}
