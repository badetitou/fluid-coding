//! The generic ACP adapter (ADR-0054): runs any Agent Client Protocol agent command as one fluid
//! agent run. `AgentPort` stays the boundary; no ACP type leaves this module. The agent's message
//! text is read as the one-object final answer (`answer.rs`), so the patch/messages contract holds.
//!
//! | File            | Responsibility                                              |
//! |-----------------|-------------------------------------------------------------|
//! | `process.rs`    | spawn, process group, stderr, exit                          |
//! | `client.rs`     | what the client declares, the request handlers, the turn    |
//! | `shared.rs`     | the state the handlers share (access, progress, text, inbox)|
//! | `update.rs`     | `session/update` to `AgentEvent` (pure)                     |
//! | `permission.rs` | `session/request_permission` from the ADR-0040 table (pure) |
//! | `fs.rs`         | `fs/read_text_file`, `fs/write_text_file` inside the workdir |
//! | `questions.rs`  | `elicitation/create` forms and the answer inbox (ADR-0044)  |
//! | `model.rs`      | picks the model config option (pure)                        |
//! | `prompt.rs`     | the run prompt and trace seed (pure)                        |
//! | `answer.rs`     | the final answer text to `AgentResponse` (pure)             |

use std::{future::Future, path::PathBuf, pin::Pin, sync::Arc};

use agent_client_protocol::v1::schema::StopReason;
use fluid_core::{AgentProgress, AgentRequest, AgentResponse, PluginError};
use tokio::sync::watch;

use crate::agents::{
    access::{Access, Workdir},
    runs::STOPPED_BY_USER,
    tool_servers::McpServerSpec,
};
use crate::telemetry::RunTelemetry;
use answer::{answer_response, text_response};
use prompt::{build_prompt, run_seed};

mod answer;
mod client;
mod elicit;
mod fs;
mod mode;
mod model;
mod permission;
mod process;
mod prompt;
mod questions;
mod shared;
mod update;

#[cfg(test)]
mod answer_tests;
#[cfg(test)]
mod confined_tests;
#[cfg(test)]
mod live_tests;
#[cfg(test)]
mod run_stop_tests;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod servers_tests;

pub(crate) use questions::answer_question;

/// The `PluginError::code` of a confined run that was refused because the agent cannot be gated.
/// Nothing was sent: the refusal comes before the prompt.
pub(crate) const NOT_CONFINABLE: &str = "agent_not_confinable";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AcpConfig {
    pub(crate) plugin_id: String,
    pub(crate) provider_id: String,
    pub(crate) label: String,
    /// The ACP agent command, split on whitespace into argv; never a shell.
    pub(crate) command: String,
    /// Applied over ACP when the agent advertises a model option; otherwise the run goes on without it.
    pub(crate) model: Option<String>,
    /// Where the agent runs; only a task worktree may receive write access (ADR-0040).
    pub(crate) cwd: Option<Workdir>,
    pub(crate) telemetry: RunTelemetry,
    /// Registers the process for `stop_run` under this key instead of the conversation id.
    pub(crate) run_key: Option<String>,
    /// The project's own MCP servers (a pharo project's PLexus server), declared in `session/new`.
    pub(crate) tool_servers: Vec<McpServerSpec>,
    /// A confined review run (#319). The agent must offer a mode that sends its tool use through
    /// fluid's permission answers (`read-only` or `default`), else the run is refused with
    /// `NOT_CONFINABLE` before the prompt is sent. The agent also gets only an allowlisted environment
    /// (no server tokens) and the caller's prompt without the chat framing.
    pub(crate) must_be_gated: bool,
}

/// Runs the agent command as one ACP session and returns its final answer. Progress, when given,
/// receives text and tool calls as the agent streams them.
pub(crate) fn run(
    request: AgentRequest,
    config: AcpConfig,
    progress: Option<Arc<dyn AgentProgress>>,
) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send>> {
    Box::pin(async move { execute(request, config, progress).await })
}

async fn execute(
    request: AgentRequest,
    config: AcpConfig,
    progress: Option<Arc<dyn AgentProgress>>,
) -> Result<AgentResponse, PluginError> {
    let fail = |message: String| PluginError::new(config.plugin_id.clone(), message);
    if request.task_key.trim().is_empty() {
        return Err(fail("taskKey must not be empty".into()));
    }
    // A confined run never falls back on the server's own directory: it must be told where to run.
    if config.must_be_gated && config.cwd.is_none() {
        return Err(fail("a confined run needs a working directory".into()));
    }
    let access = Access::resolve(request.trust, config.cwd.as_ref());
    let root = working_directory(&config).map_err(&fail)?;
    let (spawned, pipes) = process::spawn(&config, &request)?;
    let (cancel, cancelled) = watch::channel(false);
    // A stop asks the agent to cancel its turn first; the kill follows after a grace period.
    spawned.handle.on_stop(move || {
        let _ = cancel.send(true);
    });
    let inbox = questions::Inbox::open(request.conversation_id.as_deref());
    let shared = shared::Shared::new(access, root, progress, inbox, cancelled);
    let servers = config.tool_servers.clone();
    let model = config
        .model
        .clone()
        .or_else(|| request.model.clone())
        .filter(|model| !model.trim().is_empty());
    // A confined run sends the caller's prompt alone: the chat framing ("shape the work into issues,
    // return `agent`, `session`, `messages`") would contradict the caller's own answer contract.
    let prompt = if config.must_be_gated {
        request.prompt.clone()
    } else {
        build_prompt(&request, access)
    };
    let outcome = client::converse(
        pipes,
        shared.clone(),
        prompt,
        model,
        servers,
        config.must_be_gated,
    )
    .await;
    let stopped = spawned.handle.was_stopped();
    let (status, stderr) = spawned.finish().await;
    if shared.was_unconfined() {
        return Err(
            fail("this agent offers no mode that asks fluid before it acts".into())
                .with_code(NOT_CONFINABLE),
        );
    }
    if stopped {
        return Err(fail(STOPPED_BY_USER.into()));
    }
    let turn = outcome.map_err(|error| {
        let exit = status
            .filter(|status| !status.success())
            .map(|status| format!("; `{}` exited {status}", config.command))
            .unwrap_or_default();
        let detail = if stderr.is_empty() {
            String::new()
        } else {
            format!(": {stderr}")
        };
        fail(format!("ACP agent failed: {error}{exit}{detail}"))
    })?;
    if let Some(message) = stop_failure(&turn.stop) {
        return Err(fail(message));
    }
    Ok(final_response(&shared.answer_text(), &request, &config))
}

/// The run's absolute working directory: the task worktree or project, else where the server runs.
fn working_directory(config: &AcpConfig) -> Result<PathBuf, String> {
    let path = match &config.cwd {
        Some(workdir) => workdir.path().to_path_buf(),
        None => {
            std::env::current_dir().map_err(|error| format!("no working directory: {error}"))?
        }
    };
    std::path::absolute(&path)
        .map_err(|error| format!("cannot resolve {}: {error}", path.display()))
}

/// Why a turn that ended without a usable answer failed. `None` for a turn that ended normally.
fn stop_failure(stop: &StopReason) -> Option<String> {
    match stop {
        StopReason::EndTurn => None,
        StopReason::Cancelled => Some("The agent cancelled its turn.".into()),
        StopReason::MaxTokens => Some("The agent stopped: it reached its token limit.".into()),
        StopReason::MaxTurnRequests => {
            Some("The agent stopped: it reached its limit of model requests.".into())
        }
        StopReason::Refusal => Some("The agent refused to continue.".into()),
        other => Some(format!(
            "The agent stopped for an unknown reason: {other:?}"
        )),
    }
}

/// The streamed message text, read as the one-object answer contract when it is one.
fn final_response(text: &str, request: &AgentRequest, config: &AcpConfig) -> AgentResponse {
    match text.trim() {
        "" => text_response("Agent returned no output.", request, config),
        answer => answer_response(answer, request, config),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_end_of_turn_is_not_a_failure() {
        assert_eq!(stop_failure(&StopReason::EndTurn), None);
        for stop in [
            StopReason::Cancelled,
            StopReason::MaxTokens,
            StopReason::MaxTurnRequests,
            StopReason::Refusal,
        ] {
            assert!(stop_failure(&stop).is_some(), "{stop:?}");
        }
    }
}
