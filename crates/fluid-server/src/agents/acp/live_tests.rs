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
