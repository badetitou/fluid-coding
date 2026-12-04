//! The one git runner (ADR-0064 R4f). Every git call in the workspace goes through here: an argv
//! with no shell, a directory (`git -C <dir>`), optional environment, a typed [`GitError`] and a
//! tracing span per call. The helpers differ only in what they hand back: text, lines, one line,
//! or whether git succeeded.

use std::{
    ffi::OsStr,
    path::Path,
    process::{Command, Output},
};

use fluid_core::GitError;

/// Runs `git -C dir args...` with `envs` added; `program` replaces `git` (tests inject a missing
/// binary). Only a spawn failure is an error here; the exit status is the caller's to read.
pub(crate) fn exec(
    program: Option<&OsStr>,
    dir: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<Output, GitError> {
    let span = tracing::debug_span!("git", dir = %dir.display(), args = %args.join(" "));
    let _entered = span.enter();
    let mut command = match program {
        Some(program) => Command::new(program),
        None => Command::new("git"),
    };
    let output = command
        .arg("-C")
        .arg(dir)
        .args(args)
        .envs(envs.iter().copied())
        .output()
        .map_err(|error| {
            tracing::debug!(%error, "git could not start");
            GitError::Spawn(error.to_string())
        })?;
    tracing::debug!(status = %output.status, "git finished");
    Ok(output)
}

fn failed(args: &[&str], output: &Output) -> GitError {
    GitError::Failed {
        args: args.join(" "),
        code: output.status.code(),
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        stdout: String::from_utf8_lossy(&output.stdout).trim().to_string(),
    }
}

fn checked(dir: &Path, args: &[&str], envs: &[(&str, &str)]) -> Result<Output, GitError> {
    let output = exec(None, dir, args, envs)?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(failed(args, &output))
    }
}

fn utf8(args: &[&str], bytes: Vec<u8>) -> Result<String, GitError> {
    String::from_utf8(bytes).map_err(|_| GitError::NotUtf8 {
        args: args.join(" "),
    })
}

/// Stdout as UTF-8 text. A non-zero exit or non-UTF-8 output is an error.
pub(crate) fn text(dir: &Path, args: &[&str]) -> Result<String, GitError> {
    text_with(dir, args, &[])
}

/// Like [`text`], with extra environment variables.
pub(crate) fn text_with(
    dir: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<String, GitError> {
    let output = checked(dir, args, envs)?;
    utf8(args, output.stdout)
}

/// Stdout decoded lossily, for file content (a diff may carry any bytes) rather than names.
pub(crate) fn text_lossy(dir: &Path, args: &[&str]) -> Result<String, GitError> {
    let output = checked(dir, args, &[])?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Non-empty stdout lines, trailing whitespace trimmed.
pub(crate) fn lines(dir: &Path, args: &[&str]) -> Result<Vec<String>, GitError> {
    Ok(text(dir, args)?
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

/// The trimmed stdout, `None` when git printed nothing.
pub(crate) fn line(dir: &Path, args: &[&str]) -> Result<Option<String>, GitError> {
    let text = text(dir, args)?;
    let text = text.trim();
    Ok((!text.is_empty()).then(|| text.to_string()))
}

/// Whether git exited zero. A non-zero exit is `Ok(false)`; only a spawn failure is an error.
pub(crate) fn succeeds(dir: &Path, args: &[&str]) -> Result<bool, GitError> {
    succeeds_with(None, dir, args)
}

/// Like [`succeeds`], with the program replaced (tests inject a missing binary).
pub(crate) fn succeeds_with(
    program: Option<&OsStr>,
    dir: &Path,
    args: &[&str],
) -> Result<bool, GitError> {
    Ok(exec(program, dir, args, &[])?.status.success())
}

/// Whether `name` is a valid branch name. Only `Ok(false)` means invalid: git that could not start
/// is an error, never an invalid name.
pub(crate) fn valid_branch_name(
    program: Option<&OsStr>,
    dir: &Path,
    name: &str,
) -> Result<bool, GitError> {
    succeeds_with(program, dir, &["check-ref-format", "--branch", name])
}

/// Runs git for its effect and discards stdout.
pub(crate) fn run(dir: &Path, args: &[&str]) -> Result<(), GitError> {
    run_with(dir, args, &[])
}

/// Like [`run`], with extra environment variables.
pub(crate) fn run_with(dir: &Path, args: &[&str], envs: &[(&str, &str)]) -> Result<(), GitError> {
    checked(dir, args, envs).map(|_| ())
}

#[cfg(test)]
#[path = "git_tests.rs"]
mod tests;
