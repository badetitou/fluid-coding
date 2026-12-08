//! The production wiring of an AI review run, with no test double for the agent: the default agent is
//! resolved from the settings the way a real run resolves it, and its command is the scripted ACP agent
//! (`fixtures/acp/fake_agent.py`, `review` and `review-bare`). They need `python3` and skip without it.

use std::{collections::BTreeMap, fs, path::PathBuf};

use axum::http::{Method, StatusCode};
use fluid_core::{AgentRequest, TrustMode};
use serde_json::{Value, json};

use super::{
    inputs::{named_agent, run_agent},
    scratch::Scratch,
    test_agent::project,
};
use crate::{
    AppState,
    agents::{NOT_CONFINABLE, scripted_agent_command},
    routes::test_support::{get_on, write_on},
    settings::{self, model::GeneralSettings},
};

fn python() -> bool {
    let found = std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_ok();
    if !found {
        eprintln!("skipped: python3 is not installed");
    }
    found
}

/// An app whose default agent is Claude Code, with its saved command replaced by the scripted agent.
fn app_running(mode: &str) -> AppState {
    let state = AppState::try_new_in(project(json!({}))).expect("state");
    let settings = GeneralSettings {
        default_agent: Some("claude-code".into()),
        commands: BTreeMap::from([("claude".into(), scripted_agent_command(mode))]),
        ..GeneralSettings::default()
    };
    settings::write(&state.inner.settings_path, &settings).expect("settings");
    state
}

fn marker(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fluid-wiring-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("marker dir");
    dir.join("prompted")
}

fn request() -> AgentRequest {
    AgentRequest {
        model: None,
        attachments: Vec::new(),
        conversation_id: Some("ai-review-wiring".into()),
        task_key: "ai-review".into(),
        prompt: "REVIEW THIS".into(),
        trust: TrustMode::Task,
        files: Vec::new(),
        brief: None,
    }
}

#[tokio::test]
async fn a_resolved_agent_with_a_mode_that_asks_first_runs_in_the_empty_directory_gated() {
    if !python() {
        return;
    }
    let seen = marker("allowed");
    let state = app_running(&format!("review {}", seen.display()));
    let scratch = Scratch::create().expect("scratch");
    let agent = run_agent(&state, scratch.path()).await.expect("resolved");
    let response = agent
        .port
        .run(&request())
        .await
        .expect("a gated agent runs");
    let answer: Value = serde_json::from_str(&response.messages.join("\n")).expect("answer");
    let probe = &answer["probe"];
    assert_eq!(
        probe["mode"], "default",
        "switched to the mode that asks fluid first"
    );
    assert_eq!(
        probe["cwd"],
        json!(
            scratch
                .path()
                .canonicalize()
                .expect("dir")
                .to_string_lossy()
        ),
        "its cwd is the scratch directory, not the checkout and not the server's"
    );
    assert_eq!(probe["secret"], Value::Null, "no inherited environment");
    assert_eq!(probe["prompt"], "REVIEW THIS", "the caller's prompt alone");
    assert!(seen.exists(), "control: the prompt did reach this agent");
    let _ = fs::remove_dir_all(seen.parent().expect("dir"));
}

#[tokio::test]
async fn a_resolved_agent_with_no_such_mode_is_refused_before_any_prompt() {
    if !python() {
        return;
    }
    let seen = marker("refused");
    let state = app_running(&format!("review-bare {}", seen.display()));
    let scratch = Scratch::create().expect("scratch");
    let agent = run_agent(&state, scratch.path()).await.expect("resolved");
    let error = agent.port.run(&request()).await.expect_err("refused");
    assert_eq!(error.code, Some(NOT_CONFINABLE), "{error}");
    assert!(
        !seen.exists(),
        "the agent saw no session/prompt: nothing was sent"
    );
    let _ = fs::remove_dir_all(seen.parent().expect("dir"));
}

#[tokio::test]
async fn naming_the_agent_for_the_idle_state_starts_nothing_and_needs_no_directory() {
    let state = app_running("review");
    let named = named_agent(&state).await.expect("named");
    assert_eq!(named.port.manifest().id, "claude-code");
    assert!(
        named.identity.contains("review"),
        "the command is in the cache identity"
    );
}

#[tokio::test]
async fn a_refused_agent_is_remembered_so_the_tab_warns_before_the_next_click() {
    if !python() {
        return;
    }
    let state = app_running("review-bare");
    let app = crate::app(state.clone());
    let url = "/api/analysis/ai-review/findings";
    let (_, before) = get_on(&app, url).await;
    assert!(
        before["data"]["notice"]
            .as_str()
            .is_some_and(|notice| notice.contains("reduced environment")),
        "{before}"
    );
    assert!(
        before["data"]["agent"].is_string(),
        "it cannot be known before it was tried"
    );

    let (status, refused) = write_on(&app, Method::POST, &format!("{url}/run"), json!({})).await;
    assert_eq!(status, StatusCode::OK, "{refused}");
    assert_eq!(refused["data"]["code"], "agent_not_confinable");

    let (_, after) = get_on(&app, url).await;
    assert_eq!(after["state"], "idle");
    assert_eq!(after["data"]["agent"], Value::Null, "Run is disabled");
    let notice = after["data"]["notice"].as_str().expect("notice");
    assert!(
        notice.contains("cannot be confined") && notice.contains("nothing is sent"),
        "{notice}"
    );
}
