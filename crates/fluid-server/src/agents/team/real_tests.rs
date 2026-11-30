//! A real team run, by hand: an opencode or Claude lead and a member, the real `fluid-server mcp`
//! bridge, a temp git repo. It needs the opencode CLI, a configured model and `python3`:
//! `cargo test -p fluid-server real_opencode_team_run -- --ignored --nocapture`
//! (or `real_claude_team_run`).
//! The lead's ACP traffic is teed to `$FLUID_RECORD_ACP` (default: the temp dir) with `tee_proxy.py`.

use std::{path::PathBuf, process::Command, sync::Arc, time::Instant};

use fluid_core::{AgentEvent, AgentPort, AgentRequest, Team, TeamMember, TrustMode};

use super::tests::Sink;
use crate::{
    AppState,
    agents::{FluidAgent, access::Workdir},
    settings,
};

const TEE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/acp/tee_proxy.py");

fn git(dir: &PathBuf, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?}");
}

/// The real `fluid-server` binary, as cargo reports it (the target directory may be relocated).
fn server_binary() -> PathBuf {
    let output = Command::new(env!("CARGO"))
        .args(["build", "-p", "fluid-server", "--bin", "fluid-server"])
        .args(["--message-format=json-render-diagnostics"])
        .stderr(std::process::Stdio::inherit())
        .output()
        .expect("cargo build");
    assert!(output.status.success(), "cargo build -p fluid-server");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|message| message["reason"] == "compiler-artifact")
        .filter(|message| message["target"]["name"] == "fluid-server")
        .filter_map(|message| message["executable"].as_str().map(PathBuf::from))
        .next_back()
        .expect("cargo reports the fluid-server executable")
}

fn member(id: &str, role: &str, provider: &str) -> TeamMember {
    TeamMember {
        id: id.into(),
        role: role.into(),
        provider_id: provider.into(),
        model: None,
        instructions: None,
    }
}

/// Which agents play the lead and the member `reviewer`, and which model the lead uses.
struct Case {
    /// Registry id of the lead (`opencode`, `claude-code`).
    lead: &'static str,
    lead_model: Option<&'static str>,
    /// Registry id of the member `reviewer`.
    member: &'static str,
    /// Tee the lead's ACP traffic. Off when the lead and the member share a command.
    tee: bool,
}

#[tokio::test]
#[ignore = "needs the opencode CLI and a configured model"]
async fn real_opencode_team_run() {
    run_case(Case {
        lead: "opencode",
        lead_model: None,
        member: "opencode",
        tee: true,
    })
    .await;
}

/// Needs `claude-agent-acp` and a local Claude Code login; the lead runs haiku to limit cost.
#[tokio::test]
#[ignore = "needs claude-agent-acp, a Claude login and opencode"]
async fn real_claude_team_run() {
    run_case(Case {
        lead: "claude-code",
        lead_model: Some("haiku"),
        member: "opencode",
        tee: true,
    })
    .await;
}

/// A Claude lead and a Claude member: both run the same command, so the traffic is not teed.
#[tokio::test]
#[ignore = "needs claude-agent-acp and a Claude login"]
async fn real_claude_team_run_with_claude_member() {
    run_case(Case {
        lead: "claude-code",
        lead_model: Some("haiku"),
        member: "claude-code",
        tee: false,
    })
    .await;
}

async fn run_case(case: Case) {
    let started = Instant::now();
    let dir = std::env::temp_dir().join(format!("fluid-real-team-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let repo = dir.join("repo");
    std::fs::create_dir_all(&repo).expect("repo");
    git(&repo, &["init", "-q"]);
    for name in ["a.txt", "b.txt", "c.txt"] {
        std::fs::write(repo.join(name), name).expect("file");
    }
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "init"]);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = listener.local_addr().expect("addr").port();
    // SAFETY: an ignored, by-hand test; nothing else reads the environment while it is set.
    unsafe {
        std::env::set_var("FLUID_OTLP_PORT", port.to_string());
        // opencode allows most tools by default; ask for everything so permission requests show up.
        std::env::set_var("OPENCODE_CONFIG_CONTENT", r#"{"permission":{"*":"ask"}}"#);
        std::env::set_var(super::registry::BRIDGE_BIN_ENV, server_binary());
    }
    let state = AppState::try_new_in(dir.join("workspace")).expect("state");
    let app = crate::secured_app(state.clone(), crate::security::Policy::from_env(port));
    tokio::spawn(async move { axum::serve(listener, app).await });

    let record = std::env::var("FLUID_RECORD_ACP")
        .map(PathBuf::from)
        .unwrap_or_else(|_| dir.join("lead-acp.jsonl"));
    let lead_provider = if case.lead == "claude-code" {
        "claude"
    } else {
        "opencode"
    };
    let native = |provider: &str| match provider {
        "claude" => "claude-agent-acp",
        _ => "opencode acp",
    };
    let mut saved = settings::read(&state.inner.settings_path);
    for provider in ["claude", "opencode"] {
        let command = if provider == lead_provider && case.tee {
            format!("python3 {TEE} {} {}", record.display(), native(provider))
        } else {
            native(provider).to_string()
        };
        saved.commands.insert(provider.into(), command);
    }
    saved.selected = Some(lead_provider.into());
    std::fs::create_dir_all(state.inner.settings_path.parent().expect("dir")).expect("dir");
    settings::write(&state.inner.settings_path, &saved).expect("settings");

    let team = Team {
        id: "real".into(),
        name: "Real".into(),
        members: vec![
            TeamMember {
                model: case.lead_model.map(Into::into),
                ..member("lead", "Coordinates and delegates", case.lead)
            },
            member("reviewer", "Counts and inspects files", case.member),
        ],
        lead: Some("lead".into()),
    };
    let agent = FluidAgent::new(
        &state.inner.settings_path,
        Some(Workdir::TaskWorktree(repo.clone())),
    )
    .with_team(Some(team));
    let request = AgentRequest {
        conversation_id: Some("conv-real".into()),
        task_key: "local:1".into(),
        prompt: "You must delegate. Call your `delegate` tool once with member `reviewer` and \
                 task \"Count the files in the repo root (not .git) and report the number\". \
                 Then tell me the number the reviewer reported."
            .into(),
        trust: TrustMode::Auto,
        files: Vec::new(),
        brief: None,
        model: None,
        attachments: Vec::new(),
        team: Some("real".into()),
    };
    let sink = Arc::new(Sink::default());
    let response = agent.run_with_progress(&request, sink.clone()).await;
    let events = sink.0.lock().expect("lock").clone();
    eprintln!(
        "elapsed: {:?}; record: {}",
        started.elapsed(),
        record.display()
    );
    for event in &events {
        eprintln!("{event:?}");
    }
    let response = response.expect("the team run finishes");
    eprintln!("answer: {:?}", response.messages);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AgentEvent::Nested { .. })),
        "the member's events nest under the lead's call"
    );
    assert!(
        !events.iter().any(|event| matches!(event, AgentEvent::ToolStarted(tool) if tool.id.starts_with("delegate:"))),
        "the lead's call was matched, no synthetic parent"
    );
    assert!(
        response
            .messages
            .iter()
            .chain(response.narrative.iter())
            .any(|text| text.contains('3')),
        "{response:?}"
    );
}
