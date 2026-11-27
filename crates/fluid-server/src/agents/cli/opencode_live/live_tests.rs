//! The run against the real opencode CLI, by hand only.

use std::sync::Arc;

use fluid_core::{AgentEvent, TrustMode};

use super::tests::{Collect, config, request};
use super::*;
use crate::agents::cli::Workdir;

/// The real CLI end to end: starts `opencode serve`, runs a shell call, and reads the answer back.
/// Needs the opencode CLI and a configured model, so it is run by hand:
/// `cargo test -p fluid-server real_opencode -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "needs the opencode CLI and a configured model"]
async fn real_opencode_run_streams_a_shell_call() {
    let dir = std::env::temp_dir().join(format!("fluid-live-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch directory");
    let config = CliConfig {
        cwd: Some(Workdir::TaskWorktree(dir.clone())),
        command: "opencode run --format json".into(),
        ..config()
    };
    let mut request = request(TrustMode::Auto);
    request.prompt =
        "Run the shell command `echo live-ok` with your bash tool, then answer done.".into();
    let progress = Arc::new(Collect::default());
    let response = run(request, config, Some(progress.clone()))
        .await
        .expect("the run finishes");
    let events = progress.0.lock().expect("lock");
    assert!(
        events.iter().any(|event| matches!(
            event,
            AgentEvent::ToolStarted(tool) if tool.name == "shell"
        )),
        "{events:?}"
    );
    // The answer's wording varies from run to run; the shell output it reports is what must hold.
    assert!(
        events.iter().any(|event| matches!(
            event,
            AgentEvent::ToolFinished { output: Some(output), .. } if output.contains("live-ok")
        )),
        "{events:?}"
    );
    assert!(!response.messages.is_empty(), "{response:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
