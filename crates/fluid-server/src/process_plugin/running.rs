//! One spawned plugin process. Whatever happens, its process group is gone when `Running` is:
//! `finish` ends it and reaps it, and a dropped call (the future cancelled) still kills it.

use std::process::{ExitStatus, Stdio};

use tokio::{
    io::AsyncReadExt,
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command},
    task::JoinHandle,
    time::{Duration, timeout},
};

use super::{error::ProcessError, spec::ProcessSpec};
use crate::process_path::child_path;

/// Stderr kept per call; the rest is read and dropped so a chatty plugin never blocks on the pipe.
const STDERR_KEEP: usize = 4096;
const DRAIN_GRACE: Duration = Duration::from_millis(300);

pub(super) struct Running {
    child: Child,
    pid: Option<u32>,
    stderr: Option<JoinHandle<Vec<u8>>>,
    finished: bool,
}

impl Running {
    pub(super) fn spawn(
        spec: &ProcessSpec,
    ) -> Result<(Self, ChildStdin, ChildStdout), ProcessError> {
        let mut command = Command::new(&spec.program);
        // A third-party plugin gets an allowlist, not the server's environment (which may hold
        // GITHUB_TOKEN, LLM keys, ...), then what its own manifest declares.
        command
            .args(&spec.args)
            .env_clear()
            .envs(allowed_env(std::env::vars()))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(path) = child_path() {
            command.env("PATH", path);
        }
        command.envs(spec.env.iter().map(|(key, value)| (key, value)));
        if let Some(dir) = &spec.dir {
            command.current_dir(dir);
        }
        // Its own group, so the end of the call also ends what the plugin started.
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command.spawn().map_err(|error| ProcessError::Spawn {
            message: format!("`{}`: {error}", spec.program.display()),
        })?;
        let pid = child.id();
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take().map(|pipe| tokio::spawn(drain(pipe)));
        let running = Self {
            child,
            pid,
            stderr,
            finished: false,
        };
        match (stdin, stdout) {
            (Some(stdin), Some(stdout)) => Ok((running, stdin, stdout)),
            _ => Err(ProcessError::Io {
                message: "the process has no stdio pipes".into(),
            }),
        }
    }

    /// Kills the group, reaps the process and returns its exit and what it wrote to stderr.
    pub(super) async fn finish(mut self) -> (Option<ExitStatus>, Vec<u8>) {
        self.finished = true;
        if let Some(pid) = self.pid {
            kill_group(pid).await;
        }
        let _ = self.child.start_kill();
        let status = self.child.wait().await.ok();
        let stderr = match self.stderr.take() {
            Some(reader) => match timeout(DRAIN_GRACE, reader).await {
                Ok(Ok(bytes)) => bytes,
                _ => Vec::new(),
            },
            None => Vec::new(),
        };
        (status, stderr)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        if let Some(handle) = &self.stderr {
            handle.abort();
        }
        if let Some(pid) = self.pid {
            kill_group_now(pid);
        }
    }
}

/// The variables a plugin inherits: its home, locale and temp directory. `PATH` is set separately.
pub(super) fn allowed_env(vars: impl Iterator<Item = (String, String)>) -> Vec<(String, String)> {
    vars.filter(|(name, _)| {
        matches!(name.as_str(), "HOME" | "LANG" | "TMPDIR") || name.starts_with("LC_")
    })
    .collect()
}

async fn drain(mut pipe: ChildStderr) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut buffer = [0u8; 1024];
    loop {
        match pipe.read(&mut buffer).await {
            Ok(0) | Err(_) => return kept,
            Ok(read) => {
                let room = STDERR_KEEP.saturating_sub(kept.len());
                kept.extend_from_slice(&buffer[..read.min(room)]);
            }
        }
    }
}

#[cfg(unix)]
async fn kill_group(pid: u32) {
    // An empty group (the process already ended) is not worth a line on stderr.
    let _ = Command::new("kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .stderr(Stdio::null())
        .status()
        .await;
}

#[cfg(not(unix))]
async fn kill_group(_pid: u32) {}

#[cfg(unix)]
fn kill_group_now(pid: u32) {
    let _ = std::process::Command::new("kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(unix))]
fn kill_group_now(_pid: u32) {}
