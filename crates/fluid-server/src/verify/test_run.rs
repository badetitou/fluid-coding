//! Runs the project's test command once, in one scratch worktree, bounded by a timeout. The command is
//! an argv (no shell) from the project config; the only thing added is the list of test files the agent
//! wrote, where the config has the `{tests}` token. The child leads its own process group and gets
//! only an allowlisted environment, so a timeout ends the tools it started and the server's variables
//! never reach agent-written test code.

use std::{path::Path, process::Stdio, time::Duration};

use fluid_core::{TEST_FILES_TOKEN, TestRun};
use tokio::io::{AsyncRead, AsyncReadExt};

use crate::process_spawn::{Env, kill_group, piped_command};

/// Variables a test toolchain commonly needs beyond the allowlist (`HOME`, `LANG`, `LC_*`, `TMPDIR`).
const TOOLCHAIN_ENV: &[&str] = &[
    "CARGO_HOME",
    "RUSTUP_HOME",
    "CARGO_TARGET_DIR",
    "NVM_DIR",
    "PNPM_HOME",
    "JAVA_HOME",
    "GOPATH",
    "VIRTUAL_ENV",
];

/// Bytes of output kept for the error text; the rest is drained and dropped.
const OUTPUT_TAIL: usize = 2_000;

/// Exit statuses a shell uses for "found but not executable" and "not found".
const NOT_EXECUTABLE: i32 = 126;
const NOT_FOUND: i32 = 127;

/// The argv with `{tests}` replaced by `files` (one argument each).
pub(super) fn argv(command: &[String], files: &[String]) -> Vec<String> {
    command
        .iter()
        .flat_map(|part| {
            if part == TEST_FILES_TOKEN {
                files.to_vec()
            } else {
                vec![part.clone()]
            }
        })
        .collect()
}

/// Keeps the last `OUTPUT_TAIL` bytes of a stream and drains the rest, so a chatty test cannot fill a
/// pipe and block, nor grow the server's memory.
async fn tail(mut reader: impl AsyncRead + Unpin) -> String {
    let mut kept: Vec<u8> = Vec::new();
    let mut chunk = [0_u8; 4096];
    while let Ok(read) = reader.read(&mut chunk).await {
        if read == 0 {
            break;
        }
        kept.extend_from_slice(&chunk[..read]);
        if kept.len() > OUTPUT_TAIL {
            let cut = kept.len() - OUTPUT_TAIL;
            kept.drain(..cut);
        }
    }
    String::from_utf8_lossy(&kept).trim().to_string()
}

/// Ends the child's process group when dropped, whatever ended the wait (timeout, cancelled request).
struct GroupKill(u32);

impl Drop for GroupKill {
    fn drop(&mut self) {
        kill_group(self.0);
    }
}

/// Runs `command` in `cwd`. Passing is exit 0; a launch failure (not found, not executable, killed by
/// a signal) is infrastructure, never a failing test.
pub(super) async fn run_tests(
    command: &[String],
    cwd: &Path,
    files: &[String],
    timeout: Duration,
) -> (TestRun, String) {
    let Some((program, args)) = argv(command, files)
        .split_first()
        .map(|(p, a)| (p.clone(), a.to_vec()))
    else {
        return (
            TestRun::Infra("the test command is empty".into()),
            String::new(),
        );
    };
    let mut std_command = piped_command(&program, &args, Some(cwd), Env::Allowlist);
    for name in TOOLCHAIN_ENV {
        if let Some(value) = std::env::var_os(name) {
            std_command.env(name, value);
        }
    }
    let mut child = tokio::process::Command::from(std_command);
    child.stdin(Stdio::null()).kill_on_drop(true);
    let mut child = match child.spawn() {
        Ok(child) => child,
        Err(error) => {
            tracing::warn!(%error, program, "verify: the test command did not start");
            return (
                TestRun::Infra(format!("`{program}` did not start: {error}")),
                String::new(),
            );
        }
    };
    let _group = child.id().map(GroupKill);
    let out = child.stdout.take().map(|pipe| tokio::spawn(tail(pipe)));
    let err = child.stderr.take().map(|pipe| tokio::spawn(tail(pipe)));
    let waited = tokio::time::timeout(timeout, child.wait()).await;
    let output = async {
        let mut text = String::new();
        for handle in [out, err].into_iter().flatten() {
            if let Ok(part) = handle.await {
                text.push_str(&part);
                text.push('\n');
            }
        }
        text.trim().to_string()
    };
    match waited {
        Err(_) => {
            // The group guard kills the tools the command started; `kill_on_drop` ends the child.
            let _ = child.start_kill();
            (TestRun::Timeout, String::new())
        }
        Ok(Err(error)) => (
            TestRun::Infra(format!("waiting for the test command failed: {error}")),
            String::new(),
        ),
        Ok(Ok(status)) => {
            let text = tokio::time::timeout(Duration::from_secs(2), output)
                .await
                .unwrap_or_default();
            let run = match status.code() {
                Some(0) => TestRun::Passed,
                Some(code @ (NOT_EXECUTABLE | NOT_FOUND)) => TestRun::Infra(format!(
                    "`{program}` exited {code} (not found or not executable)"
                )),
                Some(_) => TestRun::Failed,
                None => TestRun::Infra(format!("`{program}` was ended by a signal")),
            };
            (run, text)
        }
    }
}

#[cfg(test)]
#[path = "test_run_tests.rs"]
mod tests;
