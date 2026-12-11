//! The child-process setup and the group kill that agent runs (ACP) and process plugins share: the
//! program resolved as the CLI adapter does, piped stdio, `PATH` from `process_path`, the child
//! leading its own process group, and a working directory.
//!
//! The group kill is `kill -KILL -- -<pgid>`, so it exists on unix only. On other targets
//! `kill_group` returns false and only the direct child is ended (callers also kill the child).

use std::{
    path::Path,
    process::{Command, Stdio},
};

#[cfg(unix)]
use std::os::unix::process::CommandExt;

use crate::process_path::{child_path, resolve_program};

/// What a child inherits from the server's environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Env {
    /// Everything: an agent the user installed and runs as themselves.
    Inherit,
    /// `HOME`, `USER`, `LOGNAME`, `LANG`, `LC_*` and `TMPDIR` only: a third-party plugin never sees the
    /// server's tokens. `USER` and `LOGNAME` carry no secret; Claude Code reads its login from the macOS
    /// Keychain under that account name, so without them an agent that is logged in reports "not logged in".
    Allowlist,
}

/// The variables of `vars` that `Env::Allowlist` passes on (`PATH` is set separately).
pub(crate) fn allowed_env(vars: impl Iterator<Item = (String, String)>) -> Vec<(String, String)> {
    vars.filter(|(name, _)| {
        matches!(
            name.as_str(),
            "HOME" | "USER" | "LOGNAME" | "LANG" | "TMPDIR"
        ) || name.starts_with("LC_")
    })
    .collect()
}

/// A command with piped stdin, stdout and stderr, leading its own process group, with the search
/// `PATH`, started in `cwd`. `program` is resolved on the search path when it is a bare name.
pub(crate) fn piped_command(
    program: &str,
    args: &[String],
    cwd: Option<&Path>,
    env: Env,
) -> Command {
    let mut command = Command::new(resolve_program(program));
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if env == Env::Allowlist {
        command.env_clear().envs(allowed_env(std::env::vars()));
    }
    if let Some(path) = child_path() {
        command.env("PATH", path);
    }
    // Its own group, so ending the run can end the tools the program started as well.
    #[cfg(unix)]
    command.process_group(0);
    if let Some(dir) = cwd {
        command.current_dir(dir);
    }
    command
}

/// Kills every process in the group led by `pid`, so a tool the program started cannot keep its
/// output pipe open after it is stopped. Returns false when the group could not be signalled.
pub(crate) fn kill_group(pid: u32) -> bool {
    if cfg!(unix) {
        Command::new("kill")
            .args(["-KILL", "--", &format!("-{pid}")])
            // An empty group (the process already exited) is not worth a line on stderr.
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    } else {
        false
    }
}
