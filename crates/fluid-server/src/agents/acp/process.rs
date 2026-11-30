//! Starts the ACP agent command: argv split on whitespace (never a shell), PATH resolved as the CLI
//! adapter does, its own process group so a stop ends the tools it started, and the run registered
//! under its conversation so `stop_run` reaches it.

use std::{
    io::Read,
    process::{Command, ExitStatus, Stdio},
    thread::JoinHandle,
    time::Duration,
};

#[cfg(unix)]
use std::os::unix::process::CommandExt;

use fluid_core::{AgentRequest, PluginError};
use tokio::process::{ChildStdin, ChildStdout};

use super::AcpConfig;
use crate::agents::runs::RunHandle;
use crate::process_path::{child_path, resolve_program};

/// How long an agent that closed its pipes gets to exit before its status is read.
const EXIT_GRACE: Duration = Duration::from_millis(500);

/// The agent's stdin and stdout, handed to the connection.
pub(super) type Pipes = (ChildStdin, ChildStdout);

pub(super) struct Spawned {
    pub(super) handle: RunHandle,
    stderr: Option<JoinHandle<Vec<u8>>>,
}

pub(super) fn argv(command: &str) -> Vec<String> {
    command.split_whitespace().map(str::to_string).collect()
}

/// Must run inside the tokio runtime: the pipes are registered with it.
pub(super) fn spawn(
    config: &AcpConfig,
    request: &AgentRequest,
) -> Result<(Spawned, Pipes), PluginError> {
    let fail = |message: String| PluginError::new(config.plugin_id.clone(), message);
    let argv = argv(&config.command);
    let Some(program) = argv.first() else {
        return Err(fail(
            "no command configured for the selected provider".into(),
        ));
    };
    let mut command = Command::new(resolve_program(program));
    command
        .args(argv.iter().skip(1))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = child_path() {
        command.env("PATH", path);
    }
    // A run leads its own process group, so stopping it can end the tools the agent started as well.
    #[cfg(unix)]
    command.process_group(0);
    if let Some(workdir) = &config.cwd {
        command.current_dir(workdir.path());
    }
    let telemetry = crate::telemetry::RunTelemetry {
        traceparent: crate::telemetry::traceparent(&super::run_seed(request)),
        ..config
            .telemetry
            .for_conversation(request.conversation_id.as_deref())
    };
    telemetry.apply(&mut command, &config.provider_id);
    let child = command
        .spawn()
        .map_err(|error| fail(format!("cannot start `{}`: {error}", config.command)))?;
    let key = config
        .run_key
        .as_deref()
        .or(request.conversation_id.as_deref());
    let handle = RunHandle::start(key, child);
    let (stdin, stdout, stderr) = {
        let mut child = handle.child();
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    };
    let (Some(stdin), Some(stdout)) = (stdin, stdout) else {
        handle.terminate();
        return Err(fail(format!("`{}` has no stdio pipes", config.command)));
    };
    let pipe_error =
        |error: std::io::Error| fail(format!("cannot attach to `{}`: {error}", config.command));
    let stdin = ChildStdin::from_std(stdin).map_err(pipe_error)?;
    let stdout = ChildStdout::from_std(stdout).map_err(pipe_error)?;
    // Stderr is drained on its own thread, so a chatty agent can never block on a full pipe.
    let stderr = stderr.map(|mut stderr| {
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            // A read error only loses diagnostics; the exit status still decides the outcome.
            let _ = stderr.read_to_end(&mut buffer);
            buffer
        })
    });
    Ok((Spawned { handle, stderr }, (stdin, stdout)))
}

impl Spawned {
    /// Ends the run's process group and returns how the agent exited, with the tail of its stderr.
    /// An agent still alive after `EXIT_GRACE` is killed, so its status is then a signal.
    pub(super) async fn finish(self) -> (Option<ExitStatus>, String) {
        let Self { handle, stderr, .. } = self;
        let mut status = None;
        for _ in 0..(EXIT_GRACE.as_millis() / 25) {
            status = handle.child().try_wait().ok().flatten();
            if status.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        // Tools the agent started may outlive it; the group goes either way.
        handle.terminate();
        let status = status.or_else(|| handle.child().wait().ok());
        let stderr = stderr
            .map(|reader| reader.join().unwrap_or_default())
            .unwrap_or_default();
        let stderr = String::from_utf8_lossy(&stderr);
        let chars: Vec<char> = stderr.trim().chars().collect();
        let tail = chars[chars.len().saturating_sub(400)..].iter().collect();
        (status, tail)
    }
}
