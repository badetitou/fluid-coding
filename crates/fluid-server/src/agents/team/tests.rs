//! Registry, correlation and stop-cascade rules, without starting an agent.

use std::{
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};

use fluid_core::{AgentEvent, AgentProgress, Team, TeamMember, TrustMode};
use serde_json::json;

use super::registry::{NewTeamRun, register};
use crate::agents::runs::{RunHandle, stop_run};

pub(super) fn team() -> Team {
    let member = |id: &str, provider: &str| TeamMember {
        id: id.into(),
        role: format!("{id} role"),
        provider_id: provider.into(),
        model: None,
        instructions: None,
    };
    Team {
        id: "core".into(),
        name: "Core".into(),
        members: vec![
            member("planner", "opencode"),
            member("builder", "claude-code"),
        ],
        lead: None,
    }
}

#[derive(Default)]
pub(super) struct Sink(pub(super) Mutex<Vec<AgentEvent>>);

impl AgentProgress for Sink {
    fn emit(&self, event: AgentEvent) {
        self.0.lock().expect("lock").push(event);
    }
}

pub(super) fn new_run(conversation: &str, progress: Option<Arc<dyn AgentProgress>>) -> NewTeamRun {
    NewTeamRun {
        team: team(),
        workdir: None,
        trust: TrustMode::Propose,
        conversation_id: Some(conversation.into()),
        task_key: "local:1".into(),
        progress,
        server_url: "http://127.0.0.1:4200".into(),
        claim_wait: Duration::from_millis(100),
    }
}

#[test]
fn the_token_is_random_per_run_and_compared_whole() {
    let one = register(new_run("conv-token-1", None)).expect("one");
    let two = register(new_run("conv-token-2", None)).expect("two");
    let (_, token) = super::registry::credentials_for("conv-token-1").expect("credentials");
    assert_eq!(token.len(), 64);
    assert!(one.0.token_matches(&token));
    assert!(!two.0.token_matches(&token));
    assert!(!one.0.token_matches(""));
    assert!(!one.0.token_matches(&token[..63]));
    assert_ne!(one.0.id, two.0.id);
}

#[test]
fn the_entry_is_removed_when_the_run_settles() {
    let guard = register(new_run("conv-guard", None)).expect("run");
    let id = guard.0.id.clone();
    assert!(super::lookup(&id).is_some());
    drop(guard);
    assert!(super::lookup(&id).is_none());
}

#[test]
fn the_bridge_command_carries_the_token_in_env_and_never_in_argv() {
    let guard = register(new_run("conv-bridge", None)).expect("run");
    let bridge = guard.0.bridge().expect("bridge");
    let (_, token) = super::registry::credentials_for("conv-bridge").expect("credentials");
    assert_eq!(bridge.command, std::env::current_exe().expect("exe"));
    assert_eq!(
        bridge.args,
        [
            "mcp",
            "--server",
            "http://127.0.0.1:4200",
            "--run",
            guard.0.id.as_str()
        ]
    );
    assert!(bridge.args.iter().all(|arg| !arg.contains(&token)));
    assert_eq!(bridge.env, [("FLUID_MCP_TOKEN".to_string(), token)]);
}

#[tokio::test]
async fn a_delegation_claims_the_lead_call_with_the_same_input() {
    let guard = register(new_run("conv-claim", None)).expect("run");
    let run = &guard.0;
    run.observe_call("c1", &json!({ "command": "ls" }));
    run.observe_call("c2", &json!({ "member": "builder", "task": "fix it" }));
    run.observe_call("c3", &json!({ "member": "builder", "task": "fix it" }));
    assert_eq!(
        run.claim_parent("builder", " fix it ").await.as_deref(),
        Some("c2")
    );
    assert_eq!(
        run.claim_parent("builder", "fix it").await.as_deref(),
        Some("c3")
    );
    // Each call is claimed once; a different task never matches.
    assert_eq!(run.claim_parent("builder", "fix it").await, None);
    assert_eq!(run.claim_parent("builder", "other").await, None);
}

#[tokio::test]
async fn a_call_that_arrives_after_the_delegation_is_still_claimed() {
    let guard = register(new_run("conv-late", None)).expect("run");
    let run = guard.0.clone();
    let late = tokio::spawn(async move { run.claim_parent("builder", "task").await });
    tokio::time::sleep(Duration::from_millis(30)).await;
    guard
        .0
        .observe_call("late-1", &json!({ "member": "builder", "task": "task" }));
    assert_eq!(late.await.expect("claim").as_deref(), Some("late-1"));
}

#[test]
fn an_unmatched_delegation_gets_a_synthetic_parent_the_lead_is_told_about() {
    let sink = Arc::new(Sink::default());
    let guard = register(new_run("conv-synthetic", Some(sink.clone()))).expect("run");
    let first = guard.0.synthetic_parent("builder", "do a thing");
    let second = guard.0.synthetic_parent("builder", "do another");
    assert_eq!(
        (first.as_str(), second.as_str()),
        ("delegate:1", "delegate:2")
    );
    let events = sink.0.lock().expect("lock");
    assert!(matches!(&events[0], AgentEvent::ToolStarted(tool)
        if tool.id == "delegate:1" && tool.name == "delegate" && tool.summary.contains("builder")));
    assert_eq!(events.len(), 2);
}

fn sleeper() -> std::process::Child {
    Command::new("sleep")
        .arg("30")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("sleep starts")
}

#[test]
fn stopping_the_lead_cancels_the_active_member_first() {
    let guard = register(new_run("conv-order", None)).expect("run");
    let order = Arc::new(Mutex::new(Vec::new()));
    let child_key = "team:order:0".to_string();
    guard.0.set_child(Some(child_key.clone()));
    let child = RunHandle::start(Some(&child_key), sleeper());
    let lead = RunHandle::start(Some("conv-order"), sleeper());
    for (handle, label) in [(&child, "child"), (&lead, "lead")] {
        let order = Arc::clone(&order);
        handle.on_stop(move || order.lock().expect("lock").push(label));
    }
    assert!(stop_run("conv-order"));
    assert_eq!(*order.lock().expect("lock"), ["child", "lead"]);
    assert!(guard.0.was_stopped());
    assert!(child.was_stopped() && lead.was_stopped());
    child.terminate();
    lead.terminate();
}

#[test]
fn a_run_with_no_active_member_stops_only_the_lead() {
    let guard = register(new_run("conv-lead-only", None)).expect("run");
    let lead = RunHandle::start(Some("conv-lead-only"), sleeper());
    assert!(stop_run("conv-lead-only"));
    assert!(lead.was_stopped());
    assert!(guard.0.was_stopped(), "no member may start after a stop");
    lead.terminate();
}

#[test]
fn the_bridge_executable_can_be_named_and_must_exist() {
    use super::registry::bridge_executable;
    let here = std::env::current_exe().expect("exe");
    assert_eq!(
        bridge_executable(Some(here.clone().into())),
        Ok(here.clone())
    );
    assert_eq!(bridge_executable(None), Ok(here.clone()));
    assert_eq!(bridge_executable(Some("".into())), Ok(here));
    let missing = bridge_executable(Some("/no/such/fluid-server".into())).expect_err("missing");
    assert!(missing.contains("FLUID_MCP_BIN"), "{missing}");
}
