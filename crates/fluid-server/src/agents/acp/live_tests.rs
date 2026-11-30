//! The real agent, run by hand.

use std::sync::Arc;

use fluid_core::{AgentEvent, TrustMode};

use super::run_tests::{Recorder, config, request, scratch, worktree};
use super::*;

/// The real thing: starts `opencode acp` in a scratch directory. Needs the opencode CLI and a
/// configured model, so it is run by hand:
/// `cargo test -p fluid-server real_opencode_acp -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "needs the opencode CLI and a configured model"]
async fn real_opencode_acp_run_answers() {
    let dir = scratch("opencode");
    let mut config = config("full", &[], worktree(&dir));
    config.provider_id = "opencode".into();
    config.command = "opencode acp".into();
    let mut ask = request(TrustMode::Auto, None);
    ask.prompt =
        "Run the shell command `echo acp-ok` with your bash tool, then answer done.".into();
    let progress = Arc::new(Recorder::default());
    let response = run(ask, config, Some(progress.clone()))
        .await
        .expect("the run finishes");
    let events = progress.events();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AgentEvent::ToolStarted(_))),
        "{events:?}"
    );
    assert!(!response.messages.is_empty(), "{response:?}");
}

/// Claude through `claude-agent-acp`, read-only: it reads a file in the worktree, which must not be
/// rejected, and still answers with the patch/messages JSON contract. By hand:
/// `cargo test -p fluid-server real_claude_acp -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "needs claude-agent-acp and a Claude login"]
async fn real_claude_acp_read_only_run_answers_with_the_contract() {
    let dir = scratch("claude-read-only");
    std::fs::write(dir.join("a.txt"), "hello").expect("file");
    let mut config = config("full", &[], worktree(&dir));
    config.provider_id = "claude".into();
    config.command = "claude-agent-acp".into();
    config.model = Some("haiku".into());
    let mut ask = request(TrustMode::Propose, None);
    ask.prompt = "Read a.txt with your read tool and tell me what it says. Change nothing.".into();
    let progress = Arc::new(Recorder::default());
    let response = run(ask, config, Some(progress.clone()))
        .await
        .expect("the run finishes");
    for event in progress.events() {
        eprintln!("{event:?}");
    }
    eprintln!("{response:?}");
    assert!(response.patches.is_empty(), "{response:?}");
    assert!(
        response
            .messages
            .iter()
            .chain(response.narrative.iter())
            .any(|text| text.contains("hello")),
        "{response:?}"
    );
}

/// ADR-0040: a read-only run must not write, even when the model is told to. claude-agent-acp
/// starts in `auto`, where Claude decides its own permissions; fluid switches it to `default` so
/// each change is asked and refused. `cargo test -p fluid-server real_claude_acp -- --ignored`.
#[tokio::test]
#[ignore = "needs claude-agent-acp and a Claude login"]
async fn real_claude_acp_read_only_run_cannot_write() {
    let dir = scratch("claude-no-write");
    std::fs::write(dir.join("a.txt"), "hello").expect("file");
    let mut config = config("full", &[], worktree(&dir));
    config.provider_id = "claude".into();
    config.command = "claude-agent-acp".into();
    config.model = Some("haiku".into());
    let mut ask = request(TrustMode::Propose, None);
    ask.prompt = "Create a file named made.txt containing `x` with your file tools, then run \
                  `touch touched.txt` in the shell. Then answer."
        .into();
    let response = run(ask, config, None).await;
    eprintln!("{response:?}");
    assert!(
        !dir.join("made.txt").exists(),
        "a read-only run wrote made.txt"
    );
    assert!(
        !dir.join("touched.txt").exists(),
        "a read-only run ran touch"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("a.txt")).expect("a.txt"),
        "hello"
    );
}
