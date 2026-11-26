//! Optional LLM adapter. The prompt contains only deterministic facts and a tone; the returned
//! text is stored with `deterministic: false` and is never treated as evidence.

use std::{future::Future, pin::Pin, process::Command};

use fluid_core::{
    CURRENT_CONTRACT_VERSION, NarrativePort, NarrativeRequest, NarrativeResponse, PluginError,
    PluginHost, PluginKind, PluginManifest, PluginPermission, PluginRuntime,
};
use tokio::task::spawn_blocking;

use super::{CLI_ID, DEFAULT_LLM_CMD, LLM_CMD_ENV, limit_words};
use crate::process_path::{child_path, resolve_program};

/// The manifest advertises the configured executable, never a shell string.
fn entry_program() -> String {
    let command = std::env::var(LLM_CMD_ENV).unwrap_or_else(|_| DEFAULT_LLM_CMD.to_string());
    command
        .split_whitespace()
        .next()
        .unwrap_or("claude")
        .to_string()
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct CliNarrative;

impl NarrativePort for CliNarrative {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: CLI_ID.into(),
            label: "LLM narrative (CLI)".into(),
            kind: PluginKind::Narrative,
            version: "0.1.0".into(),
            capabilities: vec!["narrate".into(), "optional".into()],
            config: Some(serde_json::json!({
                "env": LLM_CMD_ENV,
                "default": DEFAULT_LLM_CMD,
            })),
            runtime: PluginRuntime::Process,
            host: PluginHost::Server,
            entry: entry_program(),
            permissions: vec![PluginPermission::ProcessSpawn, PluginPermission::NetworkOut],
            slots: Vec::new(),
            contract_version: CURRENT_CONTRACT_VERSION,
        }
    }

    fn narrate<'a>(
        &'a self,
        request: &'a NarrativeRequest,
    ) -> Pin<Box<dyn Future<Output = Result<NarrativeResponse, PluginError>> + Send + 'a>> {
        let owned = request.clone();
        Box::pin(async move {
            spawn_blocking(move || execute(owned))
                .await
                .map_err(|error| {
                    PluginError::new(CLI_ID, format!("narrative task failed: {error}"))
                })?
        })
    }
}

fn execute(request: NarrativeRequest) -> Result<NarrativeResponse, PluginError> {
    let prompt = build_prompt(&request);
    let command_line = std::env::var(LLM_CMD_ENV).unwrap_or_else(|_| DEFAULT_LLM_CMD.to_string());
    let (program, args) = command_argv(&command_line, &prompt)?;
    let mut command = Command::new(resolve_program(&program));
    command.args(&args);
    if let Some(path) = child_path() {
        command.env("PATH", path);
    }
    let output = command
        .output()
        .map_err(|error| PluginError::new(CLI_ID, format!("cannot start `{program}`: {error}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail: String = stderr.trim().chars().take(400).collect();
        return Err(PluginError::new(
            CLI_ID,
            format!("`{program}` exited {}: {detail}", output.status),
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let text = limit_words(stdout.trim(), request.max_words);
    if text.is_empty() {
        return Err(PluginError::new(CLI_ID, "empty narrative response"));
    }
    Ok(NarrativeResponse {
        text,
        provider: "cli".into(),
        model: program,
        deterministic: false,
    })
}

/// Facts and tone only: no task key, no prompt from the user, no evidence from the shell.
fn build_prompt(request: &NarrativeRequest) -> String {
    let tone = if request.tone.trim().is_empty() {
        "concise".to_string()
    } else {
        request.tone.trim().to_string()
    };
    let facts = serde_json::to_string(&request.facts).unwrap_or_else(|_| "{}".to_string());
    format!(
        "Write a short narrative for a change brief. Use only the facts below. Add no new facts, \
         evidence, file names, symbols or conclusions. Tone: {tone}. Facts (JSON): {facts}. \
         Return plain text only."
    )
}

/// Split the configured command on whitespace; `{prompt}` is replaced in place, otherwise the
/// prompt is appended as one argv element. No shell is involved.
fn command_argv(command_line: &str, prompt: &str) -> Result<(String, Vec<String>), PluginError> {
    let mut tokens = command_line.split_whitespace();
    let program = tokens
        .next()
        .filter(|part| !part.is_empty())
        .ok_or_else(|| PluginError::new(CLI_ID, "empty FLUID_LLM_CMD"))?
        .to_string();
    let mut args = Vec::new();
    let mut inserted = false;
    for token in tokens {
        if token.contains("{prompt}") {
            args.push(token.replace("{prompt}", prompt));
            inserted = true;
        } else {
            args.push(token.to_string());
        }
    }
    if !inserted {
        args.push(prompt.to_string());
    }
    Ok((program, args))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_declares_process_runtime_and_explicit_permissions() {
        let manifest = CliNarrative.manifest();
        manifest.validate().expect("valid manifest");
        assert_eq!(manifest.runtime, PluginRuntime::Process);
        assert_eq!(manifest.host, PluginHost::Server);
        assert!(!manifest.entry.trim().is_empty());
        assert_eq!(
            manifest.permissions,
            vec![PluginPermission::ProcessSpawn, PluginPermission::NetworkOut]
        );
        assert_eq!(manifest.contract_version, CURRENT_CONTRACT_VERSION);
    }

    #[test]
    fn default_command_appends_one_prompt_argument() {
        let (program, args) = command_argv(DEFAULT_LLM_CMD, "PROMPT").expect("argv");
        assert_eq!(program, "claude");
        assert_eq!(args, vec!["-p".to_string(), "PROMPT".to_string()]);
    }

    #[test]
    fn custom_command_can_place_the_prompt_anywhere() {
        let (program, args) = command_argv("llm --prompt={prompt} --fast", "PROMPT").expect("argv");
        assert_eq!(program, "llm");
        assert_eq!(
            args,
            vec!["--prompt=PROMPT".to_string(), "--fast".to_string()]
        );
    }

    #[test]
    fn prompt_uses_facts_and_tone_only() {
        let facts = serde_json::json!({ "risk": { "level": "high" } });
        let prompt = build_prompt(&NarrativeRequest {
            facts: facts.clone(),
            tone: "review".into(),
            max_words: 40,
        });
        assert!(prompt.contains("review"));
        assert!(prompt.contains(&serde_json::to_string(&facts).expect("facts")));
        assert!(!prompt.contains("40"));
    }
}
