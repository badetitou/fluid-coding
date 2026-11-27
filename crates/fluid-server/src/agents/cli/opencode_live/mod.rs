//! opencode through its local server (ADR-0042). `opencode run --format json` reports a tool call
//! only once it has finished; the server's event stream reports it when opencode calls it, and
//! reports a sub-agent's work while it runs. The run starts a server for itself, sends the prompt,
//! turns the events into progress, and parses the answer as before.

mod client;
#[cfg(test)]
mod event_tests;
mod events;
#[cfg(test)]
mod live_tests;
mod serve;
#[cfg(test)]
mod tests;

use std::{sync::Arc, time::Duration};

use fluid_core::{AgentProgress, AgentRequest, AgentResponse, PluginError};
use serde_json::{Value, json};

use super::access::Access;
use super::parse::{answer_response, text_response};
use super::prompt::build_prompt;
use super::{CliConfig, STOPPED_BY_USER};
use client::Client;
use events::LiveRun;

/// How long a finished-looking run waits for a sub-agent to wake its parent. The wake follows the
/// sub-agent's end within milliseconds, so this only covers a slow scheduler.
const IDLE_GRACE: Duration = Duration::from_millis(1_500);

/// Runs one prompt through a fresh opencode server and returns the answer. Progress is emitted as
/// the run goes. A stop ends the server, which ends the run as stopped by the user.
pub(super) async fn run(
    request: AgentRequest,
    config: CliConfig,
    progress: Option<Arc<dyn AgentProgress>>,
) -> Result<AgentResponse, PluginError> {
    let plugin = config.plugin_id.clone();
    if request.task_key.trim().is_empty() {
        return Err(PluginError::new(plugin, "taskKey must not be empty"));
    }
    let access = Access::resolve(request.trust, config.cwd.as_ref());
    let serve::Serving {
        run: handle,
        base_url,
        password,
    } = serve::start(&config, request.conversation_id.as_deref()).await?;
    let outcome = drive(
        &base_url,
        &password,
        &request,
        &config,
        access,
        progress.as_deref(),
        IDLE_GRACE,
    )
    .await;
    let stopped = handle.was_stopped();
    serve::shut_down(handle).await;
    if stopped {
        return Err(PluginError::new(plugin, STOPPED_BY_USER));
    }
    let answer = outcome?;
    if answer.trim().is_empty() {
        return Ok(text_response(
            "opencode returned no answer.",
            &request,
            &config,
        ));
    }
    Ok(answer_response(&answer, &request, &config))
}

/// The conversation with the server: subscribe, create the session, send the prompt, then follow
/// the events until the run is idle. Returns the root session's answer.
async fn drive(
    base_url: &str,
    password: &str,
    request: &AgentRequest,
    config: &CliConfig,
    access: Access,
    progress: Option<&dyn AgentProgress>,
    idle_grace: Duration,
) -> Result<String, PluginError> {
    let plugin = config.plugin_id.clone();
    let fail = |step: &str| {
        let plugin = plugin.clone();
        let step = step.to_string();
        move |error: String| PluginError::new(plugin.clone(), format!("{step}: {error}"))
    };
    let client = Client::new(base_url, password).map_err(fail("cannot reach opencode"))?;
    let mut stream = client
        .subscribe()
        .await
        .map_err(fail("cannot follow opencode"))?;
    let session = client
        .create_session(&session_body(request, config))
        .await
        .map_err(fail("opencode"))?;
    client
        .send_prompt(&session, &build_prompt(request, access))
        .await
        .map_err(fail("opencode"))?;
    let mut run = LiveRun::new(&session);
    loop {
        let next = if run.idle() {
            match tokio::time::timeout(idle_grace, stream.next()).await {
                Ok(next) => next,
                Err(_) => break,
            }
        } else {
            stream.next().await
        };
        let Some(next) = next else {
            if run.idle() {
                break;
            }
            return Err(fail("opencode")(
                "the event stream ended before the run finished".into(),
            ));
        };
        let event = next.map_err(fail("opencode event stream failed"))?;
        let update = run.apply(&event);
        if let Some(progress) = progress {
            for agent_event in update.events {
                progress.emit(agent_event);
            }
        }
        if let Some((session, permission)) = update.permission {
            let action = event
                .pointer("/data/action")
                .and_then(Value::as_str)
                .unwrap_or_default();
            client
                .reply_permission(&session, &permission, approves(access, action))
                .await
                .map_err(fail("opencode"))?;
        }
        if let Some(failure) = update.failure {
            return Err(PluginError::new(plugin, failure));
        }
    }
    Ok(run.answer().to_string())
}

/// Whether a permission the agent asked for is granted. Only a task worktree may edit, and only
/// `auto` trust may run commands, as for the CLI (ADR-0040).
fn approves(access: Access, action: &str) -> bool {
    match access {
        Access::EditAndRun => true,
        Access::Edit => action.contains("edit") || action.contains("write"),
        Access::ReadOnly => false,
    }
}

/// The session to create: titled for the task, with the agent and model the command names.
fn session_body(request: &AgentRequest, config: &CliConfig) -> Value {
    let argv = config.argv();
    let mut body = json!({ "title": format!("fluid-coding {}", request.task_key) });
    if let Some(agent) = flag_value(&argv, &["--agent"]) {
        body["agent"] = json!(agent);
    }
    if let Some(model) = flag_value(&argv, &["-m", "--model"]).and_then(|spec| model_ref(&spec)) {
        body["model"] = model;
    }
    body
}

/// The value of the first of `names` in an argv, as `--flag value` or `--flag=value`.
fn flag_value(argv: &[String], names: &[&str]) -> Option<String> {
    for (index, arg) in argv.iter().enumerate() {
        for name in names {
            if arg == name {
                return argv.get(index + 1).cloned();
            }
            if let Some(value) = arg.strip_prefix(&format!("{name}=")) {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// `provider/model#variant` as the server's model reference.
fn model_ref(spec: &str) -> Option<Value> {
    let (rest, variant) = match spec.split_once('#') {
        Some((rest, variant)) => (rest, Some(variant)),
        None => (spec, None),
    };
    let (provider, id) = rest.split_once('/')?;
    let mut model = json!({ "id": id, "providerID": provider });
    if let Some(variant) = variant.filter(|variant| !variant.is_empty()) {
        model["variant"] = json!(variant);
    }
    Some(model)
}
