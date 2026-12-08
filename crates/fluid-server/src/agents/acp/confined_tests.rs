//! A confined run (`must_be_gated`, the AI review of #319) through the real adapter and the scripted
//! agent: it runs where it is told with no inherited environment, gets the caller's prompt alone, is
//! switched to the mode that asks fluid first, and is refused outright when it has none. They need
//! `python3` and skip without it. The envelope tests need nothing.

use std::{path::Path, time::Duration};

use fluid_core::{PluginError, TrustMode, ai_review::parse_answer};
use serde_json::{Value, json};

use super::answer::answer_response;
use super::run_tests::{config, python_available, request, scratch};
use super::*;
use crate::agents::NOT_CONFINABLE;

fn confined(mode: &str, dir: &Path) -> AcpConfig {
    AcpConfig {
        must_be_gated: true,
        ..config(mode, &[], Some(Workdir::Project(dir.to_path_buf())))
    }
}

/// The probe the scripted `review` agent put in its answer.
async fn probe(config: AcpConfig, prompt: &str) -> Result<Value, PluginError> {
    let mut asked = request(TrustMode::Task, None);
    asked.prompt = prompt.into();
    let run = run(asked, config, None);
    let response = tokio::time::timeout(Duration::from_secs(30), run)
        .await
        .expect("the run ends")?;
    let answer: Value = serde_json::from_str(&response.messages.join("\n")).expect("json answer");
    Ok(answer["probe"].clone())
}

#[tokio::test]
async fn a_confined_run_is_gated_in_its_own_directory_with_no_inherited_environment() {
    if !python_available() {
        return;
    }
    let dir = scratch("confined");
    let seen = probe(confined("review", &dir), "REVIEW THIS")
        .await
        .expect("a gated agent runs");
    assert_eq!(
        seen["mode"], "default",
        "switched out of its own `auto` mode"
    );
    assert_eq!(
        seen["cwd"],
        json!(dir.canonicalize().expect("dir").to_string_lossy()),
        "it runs where it was told to, which is not a checkout"
    );
    assert_eq!(
        seen["prompt"], "REVIEW THIS",
        "the caller's prompt alone: no `shape the work into issues` framing"
    );
    assert_eq!(
        seen["secret"],
        Value::Null,
        "the server's environment stays home"
    );
}

#[tokio::test]
async fn the_same_agent_unconfined_still_inherits_the_environment_and_gets_the_chat_framing() {
    if !python_available() {
        return;
    }
    let dir = scratch("unconfined");
    let plain = config("review", &[], Some(Workdir::Project(dir)));
    let seen = probe(plain, "REVIEW THIS").await.expect("runs");
    assert!(
        seen["secret"].is_string(),
        "control: Env::Inherit passes it"
    );
    let prompt = seen["prompt"].as_str().expect("prompt");
    assert!(
        prompt.contains("Mode: task") && prompt.contains("REVIEW THIS"),
        "{prompt}"
    );
}

#[tokio::test]
async fn an_agent_with_no_mode_that_asks_first_is_refused_before_anything_is_sent() {
    if !python_available() {
        return;
    }
    let dir = scratch("bare");
    let error = probe(confined("review-bare", &dir), "REVIEW THIS")
        .await
        .expect_err("opencode-like agents cannot be confined");
    assert_eq!(
        error.code,
        Some(NOT_CONFINABLE),
        "a typed refusal, not a message to match"
    );
}

#[tokio::test]
async fn a_confined_run_without_a_directory_never_falls_back_on_the_servers_own() {
    let mut blind = config("review", &[], None);
    blind.must_be_gated = true;
    let error = probe(blind, "REVIEW THIS").await.expect_err("refused");
    assert!(
        error.message.contains("working directory"),
        "{}",
        error.message
    );
}

const ONE: &str = r#"{"rule":"correctness","path":"src/a.rs","line":2,"message":"m"}"#;

/// The answers an agent plausibly gives to "reply with {findings} only", read the way the review reads them.
fn findings_of(answer: &str) -> usize {
    let asked = request(TrustMode::Task, None);
    let response = answer_response(answer, &asked, &config("review", &[], None));
    parse_answer(&response.messages.join("\n"))
        .expect("the findings survive the adapter")
        .items
        .len()
}

#[test]
fn findings_survive_every_plausible_envelope() {
    // 1. the object alone
    assert_eq!(findings_of(&format!(r#"{{"findings":[{ONE}]}}"#)), 1);
    // 2. the chat envelope with the findings next to an empty `messages`
    let both = format!(r#"{{"agent":"x","session":"s","messages":[],"findings":[{ONE}]}}"#);
    assert_eq!(findings_of(&both), 1);
    // 3. the findings JSON as a string inside `messages`
    let inner = format!(r#"{{"findings":[{ONE}]}}"#);
    let wrapped = json!({ "agent": "x", "session": "s", "messages": [inner], "patches": [] });
    assert_eq!(findings_of(&wrapped.to_string()), 1);
    // 4. prose and a fence around it
    assert_eq!(
        findings_of(&format!("Sure!\n```json\n{{\"findings\":[{ONE}]}}\n```")),
        1
    );
}
