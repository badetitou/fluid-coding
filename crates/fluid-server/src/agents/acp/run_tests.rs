//! Whole runs against `fixtures/acp/fake_agent.py`, a scripted agent over stdio: stream, permission,
//! files, questions, cancel, and an agent that exits early. They need `python3` and skip without it.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use fluid_core::{AgentEvent, AgentProgress, AgentRequest, PluginError, ToolStatus, TrustMode};

use super::*;

const FAKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/acp/fake_agent.py");

#[derive(Default)]
pub(super) struct Recorder(Mutex<Vec<AgentEvent>>);

impl AgentProgress for Recorder {
    fn emit(&self, event: AgentEvent) {
        self.0.lock().expect("lock").push(event);
    }
}

impl Recorder {
    pub(super) fn events(&self) -> Vec<AgentEvent> {
        self.0.lock().expect("lock").clone()
    }

    pub(super) fn tool_output(&self) -> Option<String> {
        self.events().into_iter().find_map(|event| match event {
            AgentEvent::ToolFinished { output, .. } => output,
            _ => None,
        })
    }
}

pub(super) fn python_available() -> bool {
    let found = std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_ok();
    if !found {
        eprintln!("skipped: python3 is not installed");
    }
    found
}

pub(super) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fluid-acp-run-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch directory");
    dir
}

pub(super) fn request(trust: TrustMode, conversation: Option<&str>) -> AgentRequest {
    AgentRequest {
        model: None,
        attachments: Vec::new(),
        team: None,
        conversation_id: conversation.map(str::to_string),
        task_key: "local:12".into(),
        prompt: "Do the thing".into(),
        trust,
        files: Vec::new(),
        brief: None,
    }
}

pub(super) fn config(mode: &str, extra: &[&str], dir: Option<Workdir>) -> AcpConfig {
    let command = [&["python3", FAKE, mode][..], extra].concat().join(" ");
    AcpConfig {
        plugin_id: "fluid".into(),
        provider_id: "fake-acp".into(),
        label: "Fake ACP".into(),
        command,
        model: None,
        cwd: dir,
        telemetry: RunTelemetry::disabled(),
        run_key: None,
        team_lead: None,
        tool_servers: Vec::new(),
    }
}

pub(super) fn worktree(dir: &Path) -> Option<Workdir> {
    Some(Workdir::TaskWorktree(dir.to_path_buf()))
}

async fn run_with(
    request: AgentRequest,
    config: AcpConfig,
) -> (Result<AgentResponse, PluginError>, Arc<Recorder>) {
    let progress = Arc::new(Recorder::default());
    let run = run(request, config, Some(progress.clone()));
    let result = tokio::time::timeout(Duration::from_secs(30), run)
        .await
        .expect("the run ends");
    (result, progress)
}

#[tokio::test]
async fn a_whole_run_streams_asks_permission_and_returns_the_answer() {
    if !python_available() {
        return;
    }
    let dir = scratch("full");
    let (result, progress) = run_with(
        request(TrustMode::Auto, None),
        config("full", &[], worktree(&dir)),
    )
    .await;
    let response = result.expect("the run answers");
    assert_eq!(response.messages, ["all done"]);
    assert_eq!(response.agent, "fake-acp");
    let events = progress.events();
    assert_eq!(events[0], AgentEvent::Session("sess-1".into()));
    assert!(matches!(&events[1], AgentEvent::Text(text) if text == "Working "));
    assert!(matches!(&events[2], AgentEvent::ToolStarted(tool)
        if tool.name == "shell" && tool.summary == "ls"));
    assert!(
        matches!(&events[3], AgentEvent::ToolFinished { status: ToolStatus::Done, output: Some(output), .. }
        if output.starts_with("permission:allow"))
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AgentEvent::Usage(usage) if usage.input == 20))
    );
}

#[tokio::test]
async fn a_run_outside_a_worktree_has_its_permission_rejected() {
    if !python_available() {
        return;
    }
    let dir = scratch("readonly");
    let project = Some(Workdir::Project(dir));
    let (result, progress) =
        run_with(request(TrustMode::Auto, None), config("full", &[], project)).await;
    result.expect("the run still answers");
    assert!(
        progress
            .tool_output()
            .is_some_and(|output| output.starts_with("permission:reject"))
    );
}

#[tokio::test]
async fn the_chosen_model_is_applied_when_the_agent_advertises_it() {
    if !python_available() {
        return;
    }
    let dir = scratch("model");
    let mut with_model = config("full", &[], worktree(&dir));
    with_model.model = Some("Opus".into());
    let (result, progress) = run_with(request(TrustMode::Auto, None), with_model).await;
    result.expect("the run answers");
    assert!(
        progress
            .tool_output()
            .is_some_and(|output| output.contains("opus-id"))
    );

    let mut unknown = config("full", &[], worktree(&dir));
    unknown.model = Some("not-a-model".into());
    let (result, progress) = run_with(request(TrustMode::Auto, None), unknown).await;
    result.expect("an unadvertised model does not stop the run");
    assert!(
        progress
            .tool_output()
            .is_some_and(|output| output.ends_with("model:None"))
    );
}

#[tokio::test]
async fn file_methods_stay_inside_the_workdir_and_respect_access() {
    if !python_available() {
        return;
    }
    let dir = scratch("fs");
    let outside = scratch("fs-outside").join("secret.txt");
    std::fs::write(&outside, "secret").expect("secret");
    let inside = dir.join("a.txt");
    let extra = [
        inside.to_str().expect("utf8"),
        outside.to_str().expect("utf8"),
    ];
    let (result, _) = run_with(
        request(TrustMode::Edit, None),
        config("fs", &extra, worktree(&dir)),
    )
    .await;
    assert_eq!(
        result.expect("the run answers").messages,
        [
            "read-outside:error",
            "write-outside:error",
            "write-inside:ok",
            "read-inside:ok"
        ]
    );
    assert_eq!(
        std::fs::read_to_string(&inside).as_deref().ok(),
        Some("written")
    );
    assert_eq!(
        std::fs::read_to_string(&outside).as_deref().ok(),
        Some("secret")
    );

    let read_only = Some(Workdir::Project(dir));
    let (result, _) = run_with(
        request(TrustMode::Edit, None),
        config("fs", &extra, read_only),
    )
    .await;
    assert_eq!(
        result.expect("the run answers").messages,
        [
            "read-outside:error",
            "write-outside:error",
            "write-inside:error",
            "read-inside:ok"
        ]
    );
}

#[tokio::test]
async fn an_agent_that_exits_early_fails_the_run_with_its_exit_and_stderr() {
    if !python_available() {
        return;
    }
    let dir = scratch("early");
    let (result, _) = run_with(
        request(TrustMode::Auto, None),
        config("early", &[], worktree(&dir)),
    )
    .await;
    let error = result.expect_err("the run fails").message;
    assert!(error.contains("exit status: 3"), "{error}");
    assert!(error.contains("boom: cannot start"), "{error}");
}

#[tokio::test]
async fn an_agent_that_closes_its_pipes_mid_setup_fails_the_run() {
    if !python_available() {
        return;
    }
    let dir = scratch("silent");
    let (result, _) = run_with(
        request(TrustMode::Auto, None),
        config("silent", &[], worktree(&dir)),
    )
    .await;
    assert!(
        result
            .expect_err("the run fails")
            .message
            .contains("ACP agent failed")
    );
}

#[tokio::test]
async fn a_missing_command_and_an_empty_task_key_are_typed_errors() {
    let mut missing = config("full", &[], None);
    missing.command = "definitely-not-an-acp-agent --flag".into();
    let (result, _) = run_with(request(TrustMode::Auto, None), missing).await;
    assert!(
        result
            .expect_err("no such command")
            .message
            .contains("cannot start")
    );

    let mut blank = request(TrustMode::Auto, None);
    blank.task_key = " ".into();
    let (result, _) = run_with(blank, config("full", &[], None)).await;
    assert!(result.expect_err("blank key").message.contains("taskKey"));
}
