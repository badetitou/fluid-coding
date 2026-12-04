//! One spawned plugin process. Whatever happens, its process group is gone when `Running` is:
//! `finish` ends it and reaps it, and a dropped call (the future cancelled) still kills it. The
//! setup and the group kill are shared with agent runs (`process_spawn`); on a target without
//! process groups only the direct child is killed.

use tokio::{
    io::AsyncReadExt,
    process::{Child, ChildStderr, ChildStdin, ChildStdout},
    task::JoinHandle,
    time::{Duration, timeout},
};

use super::{error::ProcessError, spec::ProcessSpec};
use crate::process_spawn::{Env, kill_group, piped_command};

/// Raw stderr kept per call; the rest is read and dropped so a chatty plugin never blocks on the
/// pipe. It is redacted whole before anything is cut from it, so a secret that straddles a cut
/// never leaks as a partial prefix.
const STDERR_KEEP: usize = 64 * 1024;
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
        // A third-party plugin gets an allowlist, not the server's environment (which may hold
        // GITHUB_TOKEN, LLM keys, ...), then what its own manifest declares.
        let program = spec.program.to_string_lossy();
        let mut command = tokio::process::Command::from(piped_command(
            &program,
            &spec.args,
            spec.dir.as_deref(),
            Env::Allowlist,
        ));
        command
            .envs(spec.env.iter().map(|(key, value)| (key, value)))
            .kill_on_drop(true);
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

    /// Kills the group, reaps the process and returns its exit and what it wrote to stderr (raw).
    pub(super) async fn finish(mut self) -> (Option<std::process::ExitStatus>, Vec<u8>) {
        self.finished = true;
        if let Some(pid) = self.pid {
            kill_group(pid);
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
            kill_group(pid);
        }
    }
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
