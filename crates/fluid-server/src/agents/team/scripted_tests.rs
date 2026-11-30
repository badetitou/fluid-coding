//! Whole team runs with scripted ACP agents (`fixtures/acp/fake_agent.py`). The lead is the `lead`
//! mode, which announces `delegate` calls the way an agent does before it calls the MCP tool; the test
//! plays the MCP bridge by posting to the delegate route itself. They need `python3`.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use fluid_core::{AgentEvent, AgentPort, AgentRequest, AgentResponse, PluginError, TrustMode};
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tower::ServiceExt;

use super::{
    credentials_for, lookup,
    tests::{Sink, team},
};
use crate::{
    AppState,
    agents::{FluidAgent, access::Workdir, runs::STOPPED_BY_USER, runs::stop_run},
    settings,
};

const FAKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/acp/fake_agent.py");

fn python_available() -> bool {
    let found = std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_ok();
    if !found {
        eprintln!("skipped: python3 is not installed");
    }
    found
}

struct Harness {
    state: AppState,
    dir: PathBuf,
    sink: Arc<Sink>,
    conversation: String,
}

impl Harness {
    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn app(&self) -> Router {
        crate::app(self.state.clone())
    }

    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(self.file("member.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn events(&self) -> Vec<AgentEvent> {
        self.sink.0.lock().expect("lock").clone()
    }
}

fn setup(name: &str, lead_command: String, member_command: String) -> Harness {
    let dir = std::env::temp_dir().join(format!("fluid-team-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let state = AppState::try_new_in(dir.clone()).expect("state");
    let mut saved = settings::read(&state.inner.settings_path);
    saved.commands.insert("opencode".into(), lead_command);
    saved.commands.insert("claude".into(), member_command);
    saved.selected = Some("opencode".into());
    if let Some(parent) = state.inner.settings_path.parent() {
        std::fs::create_dir_all(parent).expect("settings dir");
    }
    settings::write(&state.inner.settings_path, &saved).expect("settings");
    Harness {
        state,
        dir,
        sink: Arc::new(Sink::default()),
        conversation: format!("conv-{name}"),
    }
}

fn harness(name: &str, lead_tasks: &[&str], trust: TrustMode) -> (Harness, RunningLead) {
    let path = |file: &str| {
        std::env::temp_dir()
            .join(format!("fluid-team-{name}-{}", std::process::id()))
            .join(file)
            .display()
            .to_string()
    };
    let lead_command = format!(
        "python3 {FAKE} lead {} {} builder {}",
        path("release"),
        path("lead.marker"),
        lead_tasks.join(" ")
    );
    let member_command = format!(
        "python3 {FAKE} hold {} {} {}",
        path("gate"),
        path("member.log"),
        path("member.marker")
    );
    let harness = setup(name, lead_command, member_command);
    // A task worktree gets edit access; the project checkout is read-only (ADR-0040).
    let workdir = match trust {
        TrustMode::Auto => Workdir::TaskWorktree(harness.dir.clone()),
        _ => Workdir::Project(harness.dir.clone()),
    };
    let lead = start_lead(&harness, workdir, trust);
    (harness, lead)
}

type RunningLead = JoinHandle<Result<AgentResponse, PluginError>>;

fn request_for(harness: &Harness, trust: TrustMode) -> AgentRequest {
    AgentRequest {
        conversation_id: Some(harness.conversation.clone()),
        task_key: "local:1".into(),
        prompt: "Build the thing".into(),
        trust,
        files: Vec::new(),
        brief: None,
        model: None,
        attachments: Vec::new(),
        team: Some("core".into()),
    }
}

fn start_lead(harness: &Harness, workdir: Workdir, trust: TrustMode) -> RunningLead {
    let agent =
        FluidAgent::new(&harness.state.inner.settings_path, Some(workdir)).with_team(Some(team()));
    let request = request_for(harness, trust);
    let sink = harness.sink.clone();
    tokio::spawn(async move { agent.run_with_progress(&request, sink).await })
}

async fn until(what: &str, mut ready: impl FnMut() -> bool) {
    for _ in 0..1000 {
        if ready() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timed out waiting for {what}");
}

/// Waits until the lead announced `delegate-<n>` and the team run is registered.
async fn lead_ready(harness: &Harness, calls: usize) -> (String, String) {
    until("the lead's delegate calls", || {
        let announced = harness
            .events()
            .iter()
            .filter(|event| matches!(event, AgentEvent::ToolStarted(tool) if tool.id.starts_with("delegate-")))
            .count();
        announced >= calls && credentials_for(&harness.conversation).is_some()
    })
    .await;
    credentials_for(&harness.conversation).expect("credentials")
}

/// What the MCP bridge sends for one `delegate` call.
fn bridge_call(
    harness: &Harness,
    credentials: &(String, String),
    task: &str,
) -> JoinHandle<(StatusCode, Value)> {
    let app = harness.app();
    let (run, token) = credentials.clone();
    let body = json!({ "member": "builder", "task": task }).to_string();
    tokio::spawn(async move {
        let request = Request::post(format!("/api/runs/{run}/delegate"))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::from(body))
            .expect("request");
        let response = app.oneshot(request).await.expect("response");
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("body");
        (status, serde_json::from_slice(&bytes).expect("json"))
    })
}

fn touch(path: &Path) {
    std::fs::write(path, "go").expect("touch");
}

fn nested_under<'a>(
    events: &'a [AgentEvent],
    parent: &'a str,
) -> impl Iterator<Item = &'a AgentEvent> {
    events.iter().filter_map(move |event| match event {
        AgentEvent::Nested { parent: id, event } if id == parent => Some(event.as_ref()),
        _ => None,
    })
}

#[tokio::test]
async fn a_member_runs_under_the_leads_call_and_its_events_nest_there() {
    if !python_available() {
        return;
    }
    let (harness, lead) = harness("nest", &["task-one"], TrustMode::Propose);
    let credentials = lead_ready(&harness, 1).await;
    let call = bridge_call(&harness, &credentials, "task-one");
    until("the member to start", || harness.log() == ["start"]).await;
    touch(&harness.file("gate"));
    let (status, body) = call.await.expect("delegate");
    assert_eq!(
        (status, &body),
        (StatusCode::OK, &json!({ "answer": "held ok" }))
    );
    touch(&harness.file("release"));
    let response = lead.await.expect("join").expect("the lead answers");
    // Read-only access: the lead's `delegate` call is still allowed, nothing else would be.
    assert_eq!(response.messages, ["lead done allow"]);
    let events = harness.events();
    let started = events
        .iter()
        .position(|event| matches!(event, AgentEvent::ToolStarted(tool) if tool.id == "delegate-1"))
        .expect("the lead's call is shown");
    let first_nested = events
        .iter()
        .position(|event| matches!(event, AgentEvent::Nested { .. }))
        .expect("the member's events are nested");
    assert!(
        started < first_nested,
        "the parent is shown before its children"
    );
    let inner: Vec<&AgentEvent> = nested_under(&events, "delegate-1").collect();
    assert!(
        inner
            .iter()
            .any(|event| matches!(event, AgentEvent::Text(text) if text == "member working "))
    );
    assert!(
        inner
            .iter()
            .any(|event| matches!(event, AgentEvent::ToolStarted(tool) if tool.name == "shell"))
    );
    assert!(
        !events.iter().any(|event| matches!(event, AgentEvent::ToolStarted(tool) if tool.id.starts_with("delegate:"))),
        "a matched call needs no synthetic parent"
    );
    assert!(
        !events.iter().any(
            |event| matches!(event, AgentEvent::Text(text) if text.contains("member working"))
        ),
        "the member's text never lands in the lead's own transcript"
    );
    let run_id = credentials.0;
    assert!(
        lookup(&run_id).is_none(),
        "the entry goes when the run settles"
    );
}

#[tokio::test]
async fn a_second_delegate_waits_for_the_first_member_to_finish() {
    if !python_available() {
        return;
    }
    let (harness, lead) = harness("serial", &["task-one", "task-two"], TrustMode::Propose);
    let credentials = lead_ready(&harness, 2).await;
    let first = bridge_call(&harness, &credentials, "task-one");
    until("the first member to start", || harness.log() == ["start"]).await;
    let second = bridge_call(&harness, &credentials, "task-two");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        harness.log(),
        ["start"],
        "the second member must not start yet"
    );
    assert!(!second.is_finished());
    touch(&harness.file("gate"));
    let (first_status, _) = first.await.expect("first");
    let (second_status, _) = second.await.expect("second");
    assert_eq!(
        (first_status, second_status),
        (StatusCode::OK, StatusCode::OK)
    );
    assert_eq!(harness.log(), ["start", "end", "start", "end"]);
    let events = harness.events();
    assert!(nested_under(&events, "delegate-1").count() > 0);
    assert!(nested_under(&events, "delegate-2").count() > 0);
    touch(&harness.file("release"));
    lead.await.expect("join").expect("the lead answers");
}

#[tokio::test]
async fn stopping_the_run_cancels_the_member_and_then_the_lead() {
    if !python_available() {
        return;
    }
    let (harness, lead) = harness("stop", &["task-one"], TrustMode::Propose);
    let credentials = lead_ready(&harness, 1).await;
    let call = bridge_call(&harness, &credentials, "task-one");
    until("the member to start", || harness.log() == ["start"]).await;
    assert!(stop_run(&harness.conversation));
    let (status, body) = call.await.expect("delegate");
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(body["error"]["code"], "member_failed");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains(STOPPED_BY_USER)),
        "{body}"
    );
    let error = lead
        .await
        .expect("join")
        .expect_err("the lead is stopped too");
    assert!(error.message.contains(STOPPED_BY_USER), "{error}");
    assert_eq!(harness.log(), ["start", "cancelled"]);
    assert!(
        harness.file("member.marker").exists(),
        "the member got session/cancel"
    );
    assert!(
        harness.file("lead.marker").exists(),
        "the lead got session/cancel"
    );
    // Neither process stays registered, and the entry is gone.
    assert!(!stop_run(&harness.conversation));
    assert!(lookup(&credentials.0).is_none());
}

#[tokio::test]
async fn a_delegation_with_no_matching_call_nests_under_a_synthetic_one() {
    if !python_available() {
        return;
    }
    let (harness, lead) = harness("synthetic", &["task-one"], TrustMode::Propose);
    let credentials = lead_ready(&harness, 1).await;
    touch(&harness.file("gate"));
    // The lead announced `task-one`; the bridge forwards another task, so nothing matches.
    let (status, _) = bridge_call(&harness, &credentials, "task-other")
        .await
        .expect("delegate");
    assert_eq!(status, StatusCode::OK);
    touch(&harness.file("release"));
    lead.await.expect("join").expect("the lead answers");
    let events = harness.events();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AgentEvent::ToolStarted(tool)
        if tool.id == "delegate:1" && tool.name == "delegate"))
    );
    assert!(
        nested_under(&events, "delegate:1").count() > 0,
        "nothing is dropped"
    );
    assert!(
        events.iter().any(
            |event| matches!(event, AgentEvent::ToolFinished { id, .. } if id == "delegate:1")
        )
    );
}

#[tokio::test]
async fn the_lead_declares_the_bridge_in_session_new_and_a_plain_run_declares_nothing() {
    if !python_available() {
        return;
    }
    let command = format!("python3 {FAKE} mcp");
    let harness = setup("declare", command.clone(), command);
    let workdir = Workdir::Project(harness.dir.clone());
    let led = start_lead(&harness, workdir.clone(), TrustMode::Propose)
        .await
        .expect("join")
        .expect("the lead answers");
    let servers: Vec<Value> = serde_json::from_str(&led.messages[0]).expect("declared servers");
    assert_eq!(servers.len(), 1, "{servers:?}");
    let server = &servers[0];
    assert_eq!(server["name"], "fluid");
    assert_eq!(
        server["command"],
        std::env::current_exe().expect("exe").display().to_string()
    );
    let args: Vec<&str> = server["args"]
        .as_array()
        .expect("args")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!((args[0], args[1], args[3]), ("mcp", "--server", "--run"));
    assert!(args[2].starts_with("http://127.0.0.1:"), "{args:?}");
    assert!(args[4].starts_with("team-"), "{args:?}");
    let token = &server["env"][0];
    assert_eq!(token["name"], "FLUID_MCP_TOKEN");
    let token = token["value"].as_str().expect("token");
    assert_eq!(token.len(), 64);
    assert!(
        args.iter().all(|arg| !arg.contains(token)),
        "the token is never in argv"
    );
    // Without a team, the same agent is told about no MCP server.
    let agent = FluidAgent::new(&harness.state.inner.settings_path, Some(workdir));
    let mut plain = request_for(&harness, TrustMode::Propose);
    plain.team = None;
    let answer = agent.run(&plain).await.expect("the plain run answers");
    assert_eq!(answer.messages, ["[]"]);
}
