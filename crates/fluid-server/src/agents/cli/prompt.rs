//! Prompt text and run seed for a configured agent CLI.

use fluid_core::{AgentRequest, TrustMode};

pub(super) fn run_seed(request: &AgentRequest) -> String {
    request
        .conversation_id
        .clone()
        .unwrap_or_else(|| request.task_key.clone())
}

pub(super) fn build_prompt(request: &AgentRequest) -> String {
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
