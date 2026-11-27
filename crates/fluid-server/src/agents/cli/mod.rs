//! Command execution for configured agents. Prompts are argv, never a shell string; every value
//! returned by a CLI is parsed into the core contract before it reaches a caller.

use std::{future::Future, pin::Pin, process::Command};

use fluid_core::{AgentRequest, AgentResponse, PluginError};
use tokio::task::spawn_blocking;

use crate::process_path::{child_path, resolve_program};
use crate::telemetry::RunTelemetry;

mod access;
mod parse;
mod prompt;
#[cfg(test)]
mod tests;

pub(crate) use access::Workdir;
use access::{Access, permission_args};
use parse::{answer_response, event_stream_text, parse_json, text_response, to_agent_response};
use prompt::{build_prompt, run_seed};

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
/// may build them from settings without borrowing state across the future.
pub(crate) fn run(
    request: AgentRequest,
    config: CliConfig,
) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send>> {
    let plugin = config.plugin_id.clone();
    Box::pin(async move {
        spawn_blocking(move || execute(&request, &config))
            .await
            .map_err(|error| PluginError::new(plugin, format!("agent task failed: {error}")))?
    })
}

fn execute(request: &AgentRequest, config: &CliConfig) -> Result<AgentResponse, PluginError> {
    if request.task_key.trim().is_empty() {
        return Err(PluginError::new(
            config.plugin_id.clone(),
            "taskKey must not be empty",
        ));
    }
    let argv = config.argv();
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
        .arg(build_prompt(request, access));
    if let Some(path) = child_path() {
        command.env("PATH", path);
    }
    if let Some(workdir) = &config.cwd {
        command.current_dir(workdir.path());
    }
    let telemetry = RunTelemetry {
        traceparent: crate::telemetry::traceparent(&run_seed(request)),
        ..config.telemetry.clone()
    };
    telemetry.apply(&mut command, &config.provider_id);
    let output = command.output().map_err(|error| {
        PluginError::new(
            config.plugin_id.clone(),
            format!("cannot start `{}`: {error}", config.command),
        )
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail: String = stderr.trim().chars().take(400).collect();
        return Err(PluginError::new(
            config.plugin_id.clone(),
            format!("`{}` exited {}: {detail}", config.command, output.status),
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let text = stdout.trim();
    if text.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        let message = if detail.is_empty() {
            "Agent CLI returned no output."
        } else {
            detail
        };
        return Ok(text_response(message, request, config));
    }
    if let Some(answer) = event_stream_text(text) {
        return Ok(answer_response(&answer, request, config));
    }
    match parse_json(text, &config.plugin_id) {
        Ok(value) => to_agent_response(&value, request, &config.provider_id),
        Err(_) => Ok(text_response(text, request, config)),
    }
}
