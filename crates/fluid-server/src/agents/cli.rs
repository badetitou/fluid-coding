//! Command execution for configured agents. Prompts are argv, never a shell string; every value
//! returned by a CLI is parsed into the core contract before it reaches a caller.

use std::{future::Future, path::PathBuf, pin::Pin, process::Command};

use fluid_core::{AgentRequest, AgentResponse, PatchProposal, PluginError, TrustMode};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::task::spawn_blocking;

use crate::telemetry::RunTelemetry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CliConfig {
    pub(crate) plugin_id: String,
    pub(crate) provider_id: String,
    pub(crate) label: String,
    pub(crate) command: String,
    pub(crate) cwd: Option<PathBuf>,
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
    let mut command = Command::new(program);
    command.args(argv.iter().skip(1)).arg(build_prompt(request));
    if let Some(root) = &config.cwd {
        command.current_dir(root);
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
    match parse_json(text, &config.plugin_id) {
        Ok(value) => to_agent_response(&value, request, &config.provider_id),
        Err(_) => Ok(text_response(text, request, config)),
    }
}

fn run_seed(request: &AgentRequest) -> String {
    request
        .conversation_id
        .clone()
        .unwrap_or_else(|| request.task_key.clone())
}

fn build_prompt(request: &AgentRequest) -> String {
    let files = if request.files.is_empty() {
        "files needed for the task".to_string()
    } else {
        request.files.join(", ")
    };
    let brief = request
        .brief
        .as_ref()
        .and_then(|value| serde_json::to_string(value).ok())
        .unwrap_or_else(|| "null".into());
    let trust = match request.trust {
        TrustMode::Propose => "propose: return patches only, do not write files",
        TrustMode::Edit => "edit: you may request a checkpoint, do not write files",
        TrustMode::Auto => "auto: you may request a checkpoint, do not write files",
    };
    format!(
        "You are an agent behind fluid-coding's AgentPort. Use the read-only MCP tools for facts.\n\
         Task key: {}\nTrust mode: {}\nFiles: {}\nBrief facts: {}\nUser request: {}\n\
         Return one JSON object with `agent`, `session`, `patches`, `messages` and optional `narrative`.\n\
         Each patch has `id`, `taskKey`, `files` (`path`, `hunks` with `oldStart`, `oldLines`, `newLines`), `summary`.\n\
         In edit/auto you may set `checkpoint: true`; the edit plugin enforces checkpoints. Never write files yourself.",
        request.task_key, trust, files, brief, request.prompt
    )
}

fn parse_json(stdout: &str, plugin: &str) -> Result<Value, PluginError> {
    let trimmed = stdout.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        return Ok(value);
    }
    // Some CLIs print one log line before their JSON result.
    for line in trimmed.lines().rev() {
        if let Ok(value) = serde_json::from_str::<Value>(line) {
            return Ok(value);
        }
    }
    Err(PluginError::new(
        plugin,
        "agent CLI did not return valid JSON",
    ))
}

fn parse_field<T: DeserializeOwned>(
    value: &Value,
    field: &str,
    plugin: &str,
) -> Result<Option<T>, PluginError> {
    match value.get(field) {
        None => Ok(None),
        Some(raw) => serde_json::from_value::<T>(raw.clone())
            .map(Some)
            .map_err(|error| {
                PluginError::new(plugin, format!("invalid `{field}` in agent JSON: {error}"))
            }),
    }
}

fn string_field(value: &Value, names: &[&str]) -> Option<String> {
    names
        .iter()
        .find_map(|name| value.get(*name).and_then(Value::as_str).map(str::to_string))
}

fn parse_messages(value: &Value, plugin: &str) -> Result<Vec<String>, PluginError> {
    if let Some(messages) = parse_field::<Vec<String>>(value, "messages", plugin)? {
        return Ok(messages);
    }
    for key in ["text", "output", "result"] {
        if let Some(text) = value.get(key).and_then(Value::as_str) {
            return Ok(vec![text.to_string()]);
        }
    }
    Ok(Vec::new())
}

fn text_response(text: &str, request: &AgentRequest, config: &CliConfig) -> AgentResponse {
    let conversation = request
        .conversation_id
        .clone()
        .unwrap_or_else(|| request.task_key.clone());
    AgentResponse {
        agent: config.provider_id.clone(),
        session: format!("{}-{conversation}", config.provider_id),
        patches: Vec::new(),
        messages: vec![text.to_string()],
        narrative: None,
    }
}

fn to_agent_response(
    value: &Value,
    request: &AgentRequest,
    provider_id: &str,
) -> Result<AgentResponse, PluginError> {
    if !value.is_object() {
        return Err(PluginError::new(
            provider_id,
            "agent JSON must be an object",
        ));
    }
    let patches = match parse_field::<Vec<PatchProposal>>(value, "patches", provider_id)? {
        Some(patches) => patches,
        None => match parse_field::<PatchProposal>(value, "patch", provider_id)? {
            Some(patch) => vec![patch],
            None => Vec::new(),
        },
    };
    let mut messages = parse_messages(value, provider_id)?;
    if matches!(request.trust, TrustMode::Edit | TrustMode::Auto)
        && value.get("checkpoint").and_then(Value::as_bool) == Some(true)
    {
        messages.push(crate::agents::checkpoint_notice());
    }
    Ok(AgentResponse {
        agent: string_field(value, &["agent"]).unwrap_or_else(|| provider_id.to_string()),
        session: string_field(value, &["session", "sessionID", "session_id"])
            .unwrap_or_else(|| format!("{provider_id}-{}", request.task_key)),
        patches,
        messages,
        narrative: value
            .get("narrative")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(trust: TrustMode) -> AgentRequest {
        AgentRequest {
            conversation_id: None,
            task_key: "local:12".into(),
            prompt: "Fix the parser".into(),
            trust,
            files: vec!["src/parser.ts".into()],
            brief: None,
        }
    }

    fn config(command: &str) -> CliConfig {
        CliConfig {
            plugin_id: "fluid".into(),
            provider_id: "claude".into(),
            label: "Claude".into(),
            command: command.into(),
            cwd: None,
            telemetry: RunTelemetry::disabled(),
        }
    }

    fn output() -> Value {
        serde_json::json!({
            "agent": "opencode", "session": "session-7", "messages": ["done"], "checkpoint": true,
            "patches": [{ "id": "p1", "taskKey": "local:12", "summary": "parser fix",
                "files": [{ "path": "src/parser.ts", "after": null,
                    "hunks": [{ "oldStart": 1, "oldLines": ["old"], "newLines": ["new"] }] }] }]
        })
    }

    #[test]
    fn configured_command_is_split_into_argv_without_a_shell() {
        assert_eq!(
            config("codex exec --json").argv(),
            ["codex", "exec", "--json"]
        );
        assert_eq!(config("codex exec --json").program(), "codex");
    }

    #[tokio::test]
    async fn parses_patches_and_ignores_checkpoint_in_propose_mode() {
        let response = to_agent_response(&output(), &request(TrustMode::Propose), "opencode")
            .expect("valid output");
        assert_eq!(response.session, "session-7");
        assert_eq!(response.patches.len(), 1);
        assert_eq!(response.messages, vec!["done".to_string()]);
    }

    #[tokio::test]
    async fn checkpoint_flag_is_only_an_advisory_message_in_edit_mode() {
        let response =
            to_agent_response(&output(), &request(TrustMode::Edit), "opencode").expect("valid");
        assert_eq!(response.patches.len(), 1);
        assert!(
            response
                .messages
                .contains(&crate::agents::checkpoint_notice())
        );
        assert!(response.patches[0].base_checkpoint.is_none());
    }

    #[test]
    fn rejects_malformed_patches_and_non_json_output() {
        let mut bad = output();
        bad["patches"] = serde_json::json!({ "unexpected": true });
        assert!(to_agent_response(&bad, &request(TrustMode::Propose), "opencode").is_err());
        assert!(parse_json("not json at all", "fluid").is_err());
        let noisy = parse_json("starting...\n{\"agent\":\"x\"}", "fluid").expect("json line");
        assert_eq!(noisy["agent"], "x");
    }

    #[test]
    fn plain_cli_output_becomes_a_message_from_the_selected_provider() {
        let response = execute(
            &request(TrustMode::Propose),
            &config("echo hello from the CLI"),
        )
        .expect("echo succeeds");
        assert_eq!(response.agent, "claude");
        let messages = response.messages;
        assert_eq!(messages.len(), 1);
        assert!(
            messages[0].starts_with("hello from the CLI"),
            "unexpected CLI output: {}",
            messages[0]
        );
        assert!(response.patches.is_empty());
    }

    #[test]
    fn a_missing_program_is_reported_as_a_plugin_error() {
        let error = execute(
            &request(TrustMode::Propose),
            &config("/definitely/not/a/fluid-agent-program --flag"),
        )
        .expect_err("missing program");
        assert_eq!(error.plugin, "fluid");
        assert!(error.message.contains("cannot start"));
    }
}
