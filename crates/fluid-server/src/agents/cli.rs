//! CLI-backed agent adapters. Prompts are passed as argv (never a shell string) and every value
//! returned by a CLI is parsed into the core contract before it reaches a caller.

use std::{future::Future, pin::Pin, process::Command};

use fluid_core::{
    AgentPort, AgentRequest, AgentResponse, CURRENT_CONTRACT_VERSION, PatchProposal, PluginError,
    PluginHost, PluginKind, PluginManifest, PluginPermission, PluginRuntime, TrustMode,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::task::spawn_blocking;

use super::{CLAUDE_CODE_ID, OPENCODE_ID, checkpoint_notice};

#[derive(Debug, Clone, Copy)]
struct Config {
    id: &'static str,
    label: &'static str,
    program: &'static str,
    args: &'static [&'static str],
}

const OPENCODE: Config = Config {
    id: OPENCODE_ID,
    label: "opencode CLI",
    program: "opencode",
    args: &["run", "--output-format", "json"],
};

const CLAUDE_CODE: Config = Config {
    id: CLAUDE_CODE_ID,
    label: "Claude Code CLI",
    program: "claude",
    args: &["-p", "--output-format", "json"],
};

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct OpencodeAgent;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ClaudeCodeAgent;

impl AgentPort for OpencodeAgent {
    fn manifest(&self) -> PluginManifest {
        manifest(&OPENCODE)
    }

    fn run<'a>(
        &'a self,
        request: &'a AgentRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        run(request, &OPENCODE)
    }
}

impl AgentPort for ClaudeCodeAgent {
    fn manifest(&self) -> PluginManifest {
        manifest(&CLAUDE_CODE)
    }

    fn run<'a>(
        &'a self,
        request: &'a AgentRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        run(request, &CLAUDE_CODE)
    }
}

fn manifest(config: &Config) -> PluginManifest {
    PluginManifest {
        id: config.id.into(),
        label: config.label.into(),
        kind: PluginKind::Agent,
        version: "0.1.0".into(),
        capabilities: vec!["run".into(), "patch".into(), "checkpoint-request".into()],
        config: Some(serde_json::json!({
            "command": config.program,
            "args": config.args,
        })),
        runtime: PluginRuntime::Process,
        host: PluginHost::Server,
        entry: config.program.into(),
        permissions: vec![PluginPermission::ProcessSpawn, PluginPermission::NetworkOut],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
    }
}

fn run<'a>(
    request: &'a AgentRequest,
    config: &'static Config,
) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
    let owned = request.clone();
    Box::pin(async move {
        spawn_blocking(move || execute(owned, config))
            .await
            .map_err(|error| PluginError::new(config.id, format!("agent task failed: {error}")))?
    })
}

fn execute(request: AgentRequest, config: &'static Config) -> Result<AgentResponse, PluginError> {
    if request.task_key.trim().is_empty() {
        return Err(PluginError::new(config.id, "taskKey must not be empty"));
    }
    let prompt = build_prompt(&request);
    let mut command = Command::new(config.program);
    command.args(config.args.iter().copied());
    command.arg(prompt);
    let output = command.output().map_err(|error| {
        PluginError::new(
            config.id,
            format!("cannot start `{}`: {error}", config.program),
        )
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail: String = stderr.trim().chars().take(400).collect();
        return Err(PluginError::new(
            config.id,
            format!("`{}` exited {}: {detail}", config.program, output.status),
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value = parse_json(&stdout, config.id)?;
    to_agent_response(&value, &request, config.id)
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

fn to_agent_response(
    value: &Value,
    request: &AgentRequest,
    plugin: &str,
) -> Result<AgentResponse, PluginError> {
    if !value.is_object() {
        return Err(PluginError::new(plugin, "agent JSON must be an object"));
    }
    let patches = match parse_field::<Vec<PatchProposal>>(value, "patches", plugin)? {
        Some(patches) => patches,
        None => match parse_field::<PatchProposal>(value, "patch", plugin)? {
            Some(patch) => vec![patch],
            None => Vec::new(),
        },
    };
    let mut messages = parse_messages(value, plugin)?;
    if matches!(request.trust, TrustMode::Edit | TrustMode::Auto)
        && value.get("checkpoint").and_then(Value::as_bool) == Some(true)
    {
        messages.push(checkpoint_notice());
    }
    Ok(AgentResponse {
        agent: string_field(value, &["agent"]).unwrap_or_else(|| plugin.to_string()),
        session: string_field(value, &["session", "sessionID", "session_id"])
            .unwrap_or_else(|| format!("{plugin}-{}", request.task_key)),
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

    fn output() -> Value {
        serde_json::json!({
            "agent": "opencode", "session": "session-7", "messages": ["done"], "checkpoint": true,
            "patches": [{ "id": "p1", "taskKey": "local:12", "summary": "parser fix",
                "files": [{ "path": "src/parser.ts", "after": null,
                    "hunks": [{ "oldStart": 1, "oldLines": ["old"], "newLines": ["new"] }] }] }]
        })
    }

    #[tokio::test]
    async fn parses_patches_and_ignores_checkpoint_in_propose_mode() {
        let response = to_agent_response(&output(), &request(TrustMode::Propose), OPENCODE_ID)
            .expect("valid output");
        assert_eq!(response.session, "session-7");
        assert_eq!(response.patches.len(), 1);
        assert_eq!(response.messages, vec!["done".to_string()]);
    }

    #[tokio::test]
    async fn checkpoint_flag_is_only_an_advisory_message_in_edit_mode() {
        let response =
            to_agent_response(&output(), &request(TrustMode::Edit), OPENCODE_ID).expect("valid");
        assert_eq!(response.patches.len(), 1);
        assert!(response.messages.contains(&checkpoint_notice()));
        assert!(response.patches[0].base_checkpoint.is_none());
    }

    #[test]
    fn rejects_malformed_patches_and_non_json_output() {
        let mut bad = output();
        bad["patches"] = serde_json::json!({ "unexpected": true });
        assert!(to_agent_response(&bad, &request(TrustMode::Propose), OPENCODE_ID).is_err());
        assert!(parse_json("not json at all", OPENCODE_ID).is_err());
        let noisy = parse_json("starting...\n{\"agent\":\"x\"}", OPENCODE_ID).expect("json line");
        assert_eq!(noisy["agent"], "x");
    }
}
