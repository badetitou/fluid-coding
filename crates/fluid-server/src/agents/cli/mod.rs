//! Command execution for configured agents. Prompts are argv, never a shell string; every value
//! returned by a CLI is parsed into the core contract before it reaches a caller. While the process
//! runs, its output lines are read as they come and reported as progress (see `stream`).

use std::{
    future::Future,
    io::{BufRead, BufReader, Read},
    path::Path,
    pin::Pin,
    process::{Command, Stdio},
    sync::Arc,
};

#[cfg(unix)]
use std::os::unix::process::CommandExt;

use fluid_core::{AgentEvent, AgentProgress, AgentRequest, AgentResponse, PluginError};
use tokio::task::spawn_blocking;

use crate::process_path::{child_path, resolve_program};
use crate::telemetry::RunTelemetry;

pub(in crate::agents) mod access;
mod opencode_live;
pub(in crate::agents) mod parse;
pub(in crate::agents) mod prompt;
pub(in crate::agents) mod runs;
mod stream;
#[cfg(test)]
mod tests;
mod usage;

pub(crate) use access::Workdir;
pub(crate) use opencode_live::answer_question;
pub(crate) use runs::{RunHandle, has_active_runs, stop_run};

/// The failure recorded when the user stops a run; the transcript shows it as the run's outcome.
pub(crate) const STOPPED_BY_USER: &str = "Run stopped by the user.";
use access::{Access, attachment_dir_args, permission_args};
use parse::{answer_response, document_response, event_stream_text, text_response};
use prompt::{build_prompt, run_seed};
use stream::{StreamState, final_answer, streamed_argv};
use usage::ollama_usage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CliConfig {
    pub(crate) plugin_id: String,
    pub(crate) provider_id: String,
    pub(crate) label: String,
    pub(crate) command: String,
    /// Where the process runs; only a task worktree may receive write access (ADR-0040).
    pub(crate) cwd: Option<Workdir>,
    /// Injected only when General settings enable session tracing.
    pub(crate) telemetry: RunTelemetry,
}

impl CliConfig {
    pub(crate) fn program(&self) -> &str {
        self.command.split_whitespace().next().unwrap_or_default()
    }

    fn argv(&self) -> Vec<String> {
        self.command
            .split_whitespace()
            .map(str::to_string)
            .collect()
    }
}

/// Spawns the configured CLI on a blocking thread. The request and config are owned, so callers
/// may build them from settings without borrowing state across the future. Progress, when given,
/// receives tool calls and text as the CLI prints them.
pub(crate) fn run(
    request: AgentRequest,
    config: CliConfig,
    progress: Option<Arc<dyn AgentProgress>>,
) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send>> {
    let plugin = config.plugin_id.clone();
    Box::pin(async move {
        if streams_through_server(&config) {
            return opencode_live::run(request, config, progress).await;
        }
        spawn_blocking(move || execute(&request, &config, progress.as_deref()))
            .await
            .map_err(|error| PluginError::new(plugin, format!("agent task failed: {error}")))?
    })
}

/// opencode runs through its own server when the command starts the opencode CLI, so its tool calls
/// show while they run (ADR-0042). Any other program keeps the plain command path.
fn streams_through_server(config: &CliConfig) -> bool {
    config.provider_id == "opencode"
        && Path::new(config.program())
            .file_name()
            .is_some_and(|name| name == "opencode")
}

fn execute(
    request: &AgentRequest,
    config: &CliConfig,
    progress: Option<&dyn AgentProgress>,
) -> Result<AgentResponse, PluginError> {
    if request.task_key.trim().is_empty() {
        return Err(PluginError::new(
            config.plugin_id.clone(),
            "taskKey must not be empty",
        ));
    }
    let argv = config.telemetry.args(
        &config.provider_id,
        &streamed_argv(&config.provider_id, &config.argv()),
    );
    let Some(program) = argv.first().cloned() else {
        return Err(PluginError::new(
            config.plugin_id.clone(),
            "no command configured for the selected provider",
        ));
    };
    let access = Access::resolve(request.trust, config.cwd.as_ref());
    let mut command = Command::new(resolve_program(&program));
    command
        .args(argv.iter().skip(1))
        .args(permission_args(&config.provider_id, access, &argv))
        .args(attachment_dir_args(
            &config.provider_id,
            &request.attachments,
        ))
        .arg(build_prompt(request, access))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = child_path() {
        command.env("PATH", path);
    }
    // A run leads its own process group, so stopping it can end the tools the CLI started as well.
    #[cfg(unix)]
    command.process_group(0);
    if let Some(workdir) = &config.cwd {
        command.current_dir(workdir.path());
    }
    let telemetry = RunTelemetry {
        traceparent: crate::telemetry::traceparent(&run_seed(request)),
        ..config
            .telemetry
            .for_conversation(request.conversation_id.as_deref())
    };
    telemetry.apply(&mut command, &config.provider_id);
    let child = command.spawn().map_err(|error| {
        PluginError::new(
            config.plugin_id.clone(),
            format!("cannot start `{}`: {error}", config.command),
        )
    })?;
    let run = RunHandle::start(request.conversation_id.as_deref(), child);
    // Stderr is drained on its own thread, so a chatty CLI can never block on a full pipe.
    let stderr_reader = run.child().stderr.take().map(|mut stderr| {
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            // A read error only loses diagnostics; the exit status still decides the outcome.
            let _ = stderr.read_to_end(&mut buffer);
            buffer
        })
    });
    let (stdout_text, subagents) = read_stdout(&run, config, progress)?;
    let status = run.wait().map_err(|error| {
        PluginError::new(
            config.plugin_id.clone(),
            format!("cannot wait for `{}`: {error}", config.command),
        )
    })?;
    let stderr = stderr_reader
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default();
    if run.was_stopped() {
        return Err(PluginError::new(config.plugin_id.clone(), STOPPED_BY_USER));
    }
    if !status.success() {
        let stderr = String::from_utf8_lossy(&stderr);
        let detail: String = stderr.trim().chars().take(400).collect();
        return Err(PluginError::new(
            config.plugin_id.clone(),
            format!("`{}` exited {status}: {detail}", config.command),
        ));
    }
    if let Some(progress) = progress {
        report_subagents(&program, config, &subagents, progress);
        if config.provider_id == "ollama" {
            if let Some(usage) = ollama_usage(&String::from_utf8_lossy(&stderr)) {
                progress.emit(fluid_core::AgentEvent::Usage(usage));
            }
        }
    }
    let text = stdout_text.trim();
    if text.is_empty() {
        let stderr = String::from_utf8_lossy(&stderr);
        let detail = stderr.trim();
        let message = if detail.is_empty() {
            "Agent CLI returned no output."
        } else {
            detail
        };
        return Ok(text_response(message, request, config));
    }
    if let Some(answer) = final_answer(&config.provider_id, text) {
        return Ok(answer_response(&answer, request, config));
    }
    if let Some(answer) = event_stream_text(text) {
        return Ok(answer_response(&answer, request, config));
    }
    Ok(document_response(text, request, config))
}

/// Reads the child's stdout line by line, reporting progress as each line arrives. Returns the whole
/// output for the final parse, and the sub-agents the stream started.
fn read_stdout(
    run: &RunHandle,
    config: &CliConfig,
    progress: Option<&dyn AgentProgress>,
) -> Result<(String, Vec<(String, String)>), PluginError> {
    let Some(stdout) = run.child().stdout.take() else {
        return Ok((String::new(), Vec::new()));
    };
    let mut state = StreamState::default();
    let mut collected = String::new();
    for line in BufReader::new(stdout).lines() {
        let line = line.map_err(|error| {
            PluginError::new(
                config.plugin_id.clone(),
                format!("cannot read `{}` output: {error}", config.command),
            )
        })?;
        if let Some(progress) = progress {
            for event in state.line(&config.provider_id, &line) {
                progress.emit(event);
            }
        }
        collected.push_str(&line);
        collected.push('\n');
    }
    Ok((collected, state.subagents().to_vec()))
}

/// opencode runs a sub-agent in its own session, and that session's events are not in the stream.
/// Once the run has ended, each sub-agent is read back from its session and reported under its call.
/// A session that cannot be read is reported as a note under its call, not dropped.
fn report_subagents(
    program: &str,
    config: &CliConfig,
    subagents: &[(String, String)],
    progress: &dyn AgentProgress,
) {
    for (call, session) in subagents {
        let events = match export_session(program, config, session) {
            Ok(export) => stream::transcript_events(&export, call),
            Err(error) => vec![AgentEvent::Nested {
                parent: call.clone(),
                event: Box::new(AgentEvent::Text(format!(
                    "Could not read this sub-agent's activity: {error}"
                ))),
            }],
        };
        for event in events {
            progress.emit(event);
        }
    }
}

/// `opencode session export <id>`: the session as JSON. It runs in the agent's directory, so the
/// session resolves the same way the agent did.
fn export_session(
    program: &str,
    config: &CliConfig,
    session: &str,
) -> Result<serde_json::Value, String> {
    let mut command = Command::new(resolve_program(program));
    command
        .args(["session", "export", session])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = child_path() {
        command.env("PATH", path);
    }
    if let Some(workdir) = &config.cwd {
        command.current_dir(workdir.path());
    }
    let output = command.output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("exit {}: {}", output.status, stderr.trim()));
    }
    serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
}
