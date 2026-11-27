//! Starts `opencode serve` for one run and reads the address and password it prints (ADR-0042).
//! The password lives in memory only: it is never logged, stored or put in an error message.

use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use fluid_core::PluginError;
use tokio::sync::mpsc;

use crate::agents::cli::CliConfig;
use crate::agents::cli::runs::RunHandle;
use crate::process_path::{child_path, resolve_program};

/// How long the server may take to print its address and password.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(20);
/// The stderr kept for an error message, from its end.
const STDERR_TAIL: usize = 2_000;

/// A running server for one run. Its process is owned by `run`, so a stop reaches it.
pub(super) struct Serving {
    pub(super) run: RunHandle,
    pub(super) base_url: String,
    pub(super) password: String,
}

enum Startup {
    Url(String),
    Password(String),
}

/// Starts `<program> serve` on a free loopback port in the run's directory.
pub(super) async fn start(
    config: &CliConfig,
    conversation_id: Option<&str>,
) -> Result<Serving, PluginError> {
    let plugin = config.plugin_id.clone();
    let program = config.program().to_string();
    let mut command = Command::new(resolve_program(&program));
    command
        .args(["serve", "--hostname", "127.0.0.1", "--port", "0"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = child_path() {
        command.env("PATH", path);
    }
    // The server leads its own process group, so stopping the run ends the tools it started too.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    if let Some(workdir) = &config.cwd {
        command.current_dir(workdir.path());
    }
    config
        .telemetry
        .for_conversation(conversation_id)
        .apply(&mut command, &config.provider_id);
    let child = command.spawn().map_err(|error| {
        PluginError::new(
            plugin.clone(),
            format!("cannot start `{program} serve`: {error}"),
        )
    })?;
    let run = RunHandle::start(conversation_id, child);
    let stderr_tail = Arc::new(Mutex::new(String::new()));
    if let Some(stderr) = run.child().stderr.take() {
        let tail = Arc::clone(&stderr_tail);
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if let Ok(mut tail) = tail.lock() {
                    tail.push_str(&line);
                    tail.push('\n');
                    let excess = tail.len().saturating_sub(STDERR_TAIL);
                    if excess > 0 {
                        let mut cut = excess;
                        while !tail.is_char_boundary(cut) {
                            cut += 1;
                        }
                        tail.drain(..cut);
                    }
                }
            }
        });
    }
    let (sender, mut receiver) = mpsc::unbounded_channel();
    if let Some(stdout) = run.child().stdout.take() {
        thread::spawn(move || {
            let mut url_sent = false;
            let mut password_sent = false;
            // The stream is read to its end so the server never blocks on a full pipe; only the
            // two startup lines are sent on.
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if !url_sent && let Some(url) = line.strip_prefix("server listening on ") {
                    url_sent = true;
                    let _ = sender.send(Startup::Url(url.trim().to_string()));
                } else if !password_sent
                    && let Some(password) = line.strip_prefix("server password ")
                {
                    password_sent = true;
                    let _ = sender.send(Startup::Password(password.trim().to_string()));
                }
            }
        });
    }
    let mut url = None;
    let mut password = None;
    let startup = async {
        while url.is_none() || password.is_none() {
            match receiver.recv().await {
                Some(Startup::Url(value)) => url = Some(value),
                Some(Startup::Password(value)) => password = Some(value),
                None => break,
            }
        }
    };
    let started = tokio::time::timeout(STARTUP_TIMEOUT, startup).await.is_ok();
    match (started, url, password) {
        (true, Some(base_url), Some(password)) => Ok(Serving {
            run,
            base_url,
            password,
        }),
        _ => {
            shut_down(run).await;
            let detail = stderr_tail
                .lock()
                .map(|tail| tail.trim().to_string())
                .unwrap_or_default();
            Err(PluginError::new(
                plugin,
                format!("`{program} serve` did not start: {detail}"),
            ))
        }
    }
}

/// Ends the server's process group and reaps it, off the async runtime.
pub(super) async fn shut_down(run: RunHandle) {
    let _ = tokio::task::spawn_blocking(move || {
        run.terminate();
        run.wait()
    })
    .await;
}
