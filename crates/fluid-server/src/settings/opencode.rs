//! Lists the models the opencode CLI can run, from `opencode models`. This is an I/O adapter: the
//! settings model stays pure and receives the resulting catalog.

use std::{process::Stdio, time::Duration};

use tokio::{process::Command, time::timeout};

use super::model::is_valid_model_name;
use crate::process_path::{child_path, resolve_program};

const MAX_MODELS: usize = 100;
const PROGRAM: &str = "opencode";
/// Local listing takes well under a second; a hung CLI must not stall the settings view.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Model ids as `provider/model`, one per line on stdout. Stderr is not part of the contract.
pub(crate) async fn installed_models() -> Result<Vec<String>, String> {
    let mut command = Command::new(resolve_program(PROGRAM));
    command
        .arg("models")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if let Some(path) = child_path() {
        command.env("PATH", path);
    }
    let output = timeout(TIMEOUT, command.output())
        .await
        .map_err(|_| format!("`{PROGRAM} models` timed out after {}s", TIMEOUT.as_secs()))?
        .map_err(|error| format!("cannot run `{PROGRAM} models`: {error}"))?;
    if !output.status.success() {
        return Err(format!("`{PROGRAM} models` exited with {}", output.status));
    }
    Ok(parse_models(&String::from_utf8_lossy(&output.stdout)))
}

/// Keeps only lines that are valid model ids, so no stray CLI output reaches a command template.
pub(crate) fn parse_models(stdout: &str) -> Vec<String> {
    let mut models: Vec<String> = stdout
        .lines()
        .map(str::trim)
        .filter(|name| is_valid_model_name(name))
        .map(str::to_string)
        .collect();
    models.sort();
    models.dedup();
    models.truncate(MAX_MODELS);
    models
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_provider_model_ids_and_drops_stray_output() {
        let stdout = "github-copilot/claude-haiku-5.5\n\
                      ollama/qwen3.6\n\
                      \n\
                      Loading models...\n\
                      opencode/big-pickle\n\
                      github-copilot/claude-haiku-5.5\n";
        assert_eq!(
            parse_models(stdout),
            [
                "github-copilot/claude-haiku-5.5",
                "ollama/qwen3.6",
                "opencode/big-pickle",
            ]
        );
    }

    #[test]
    fn empty_output_means_no_models() {
        assert!(parse_models("").is_empty());
    }
}
