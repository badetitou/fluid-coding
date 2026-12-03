//! Agent adapters behind the pure `fluid_core::AgentPort` seam.
//!
//! Every agent run is one Agent Client Protocol session over a local agent command (ADR-0054).
//! In the main checkout an agent never writes repository files: it returns patch proposals, and the
//! edit plugin applies patches and creates checkpoints. Only in a task worktree, in `ask` or
//! `auto` trust, may the agent edit files and run checks there (ADR-0040).

mod access;
mod acp;
mod configured;
pub(crate) mod fake;
mod fluid;
pub(crate) mod run_span;
mod runs;
pub(crate) mod tool_servers;

pub(crate) use access::Workdir;
pub(crate) use acp::answer_question;
pub(crate) use configured::ConfiguredAgent;
pub(crate) use fake::FakeAgent;
pub(crate) use fluid::FluidAgent;
pub(crate) use runs::{has_active_runs, stop_run};

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use fluid_core::{AgentEvent, AgentPort, AgentProgress, AgentResponse, PatchProposal, RunProgress};

use crate::telemetry::{RunTelemetry, endpoint_port};

pub(crate) const FLUID_ID: &str = "fluid";
pub(crate) const FAKE_ID: &str = "fake";
pub(crate) const OPENCODE_ID: &str = "opencode";
pub(crate) const CLAUDE_CODE_ID: &str = "claude-code";

/// A command that runs the scripted ACP test agent (`fixtures/acp/fake_agent.py`) in `mode`, for
/// tests that need a real run through the adapter. Needs `python3`.
#[cfg(test)]
pub(crate) fn scripted_agent_command(mode: &str) -> String {
    format!(
        "python3 {}/fixtures/acp/fake_agent.py {mode}",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// The built-in agents the plugin registry binds at startup, in listing order. Each is a
/// default-configured instance: runs still build their own adapter with `build` until R4b moves
/// agent construction behind the registry.
pub(crate) fn builtin_agents() -> Vec<Arc<dyn AgentPort>> {
    vec![
        Arc::new(FluidAgent::new(Path::new(""), None)),
        Arc::new(FakeAgent),
        Arc::new(configured_default(OPENCODE_ID, "opencode", "opencode CLI")),
        Arc::new(configured_default(
            CLAUDE_CODE_ID,
            "claude",
            "Claude Code CLI",
        )),
    ]
}

/// Resolves a plugin id to an adapter. `fluid` follows General settings; direct CLI ids keep their
/// documented defaults so older callers and setup fixtures still work.
pub(crate) fn build(
    id: &str,
    settings_path: &Path,
    cwd: Option<Workdir>,
) -> Option<Box<dyn AgentPort>> {
    build_with_tools(id, settings_path, cwd, Vec::new())
}

/// Like `build`; `tools` are
/// the project's MCP servers the run declares in `session/new` (ADR-0057).
pub(crate) fn build_with_tools(
    id: &str,
    settings_path: &Path,
    cwd: Option<Workdir>,
    tools: Vec<tool_servers::McpServerSpec>,
) -> Option<Box<dyn AgentPort>> {
    let target = (settings_path, cwd, tools);
    match id {
        FLUID_ID => Some(Box::new(
            FluidAgent::new(target.0, target.1).with_tool_servers(target.2),
        )),
        FAKE_ID => Some(Box::new(FakeAgent)),
        OPENCODE_ID => configured(OPENCODE_ID, "opencode", "opencode CLI", target),
        CLAUDE_CODE_ID => configured(CLAUDE_CODE_ID, "claude", "Claude Code CLI", target),
        _ => None,
    }
}

fn configured(
    id: &str,
    provider_id: &str,
    label: &str,
    (settings_path, cwd, tools): (&Path, Option<Workdir>, Vec<tool_servers::McpServerSpec>),
) -> Option<Box<dyn AgentPort>> {
    let settings = crate::settings::read(settings_path);
    let default = crate::settings::model::PROVIDERS
        .iter()
        .find(|provider| provider.id == provider_id)?
        .default_command;
    let command = match settings.commands.get(provider_id) {
        Some(saved) if !saved.trim().is_empty() => saved.clone(),
        _ => default.to_string(),
    };
    Some(Box::new(ConfiguredAgent::new(acp::AcpConfig {
        plugin_id: id.to_string(),
        provider_id: provider_id.to_string(),
        label: label.to_string(),
        command,
        model: settings.model_choices.get(provider_id).cloned(),
        cwd,
        telemetry: RunTelemetry::new(&settings, endpoint_port(), id),
        run_key: None,
        tool_servers: tools,
    })))
}

fn configured_default(id: &str, provider_id: &str, label: &str) -> ConfiguredAgent {
    ConfiguredAgent::new(acp::AcpConfig {
        plugin_id: id.to_string(),
        provider_id: provider_id.to_string(),
        label: label.to_string(),
        command: crate::settings::model::PROVIDERS
            .iter()
            .find(|provider| provider.id == provider_id)
            .map(|provider| provider.default_command.to_string())
            .unwrap_or_default(),
        model: None,
        cwd: None,
        telemetry: RunTelemetry::disabled(),
        run_key: None,
        tool_servers: Vec::new(),
    })
}

/// Advisory text in `AgentResponse.messages`; it never grants write permission by itself.
pub(crate) fn checkpoint_notice() -> String {
    "checkpoint requested; the edit plugin enforces checkpoints".to_string()
}

/// Registers proposed patches with the edit plugin, then records the run in the durable transcript
/// and the session index. A worktree root makes apply/checkpoint restore target the task worktree.
pub(crate) async fn record_run(
    state: &crate::AppState,
    agent_id: &str,
    request: &fluid_core::AgentRequest,
    response: &mut AgentResponse,
    root: Option<PathBuf>,
) -> Result<String, crate::error::ApiError> {
    {
        let mut patches = state.inner.patches.write().await;
        let mut roots = state.inner.patch_roots.write().await;
        for patch in &mut response.patches {
            let id = unique_patch_id(&patches, &patch.id);
            patch.id = id.clone();
            patches.insert(id.clone(), patch.clone());
            if let Some(root) = &root {
                roots.insert(id, root.clone());
            }
        }
    }
    let conversation_id = request
        .conversation_id
        .clone()
        .unwrap_or_else(new_conversation_id);
    state.inner.chat_sessions.lock().await.record(
        &conversation_id,
        agent_id,
        request,
        response,
        &crate::time::now_iso(),
    )?;
    let session = fluid_core::session_from_run(agent_id, &request.prompt, response);
    state.inner.sessions.write().await.push(session);
    Ok(conversation_id)
}

/// Forwards a run's progress from the thread that reads the CLI output to the consumer task.
struct ChannelProgress(tokio::sync::mpsc::UnboundedSender<AgentEvent>);

impl AgentProgress for ChannelProgress {
    fn emit(&self, event: AgentEvent) {
        // The consumer only stops when the run is over, so a closed channel means nobody is left to
        // show the event; the run itself carries on and settles the turn.
        let _ = self.0.send(event);
    }
}

/// Runs an agent turn that no request awaits: the conversation id is returned before the run
/// starts, and the pending turn fills in as the agent reports progress. The turn is settled with the
/// response, or with the failure, so the transcript never stays pending. `root` makes apply and
/// checkpoint restore target a task worktree; `None` is the active project.
pub(crate) async fn settle_background_run(
    state: crate::AppState,
    agent: Box<dyn AgentPort>,
    request: fluid_core::AgentRequest,
    root: Option<PathBuf>,
) {
    let conversation_id = request.conversation_id.clone().unwrap_or_default();
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    let consumer = tokio::spawn(show_progress(
        state.clone(),
        conversation_id.clone(),
        receiver,
    ));
    let progress = Arc::new(ChannelProgress(sender));
    let started_ms = run_span::now_ms();
    let outcome = agent
        .run_with_progress(&request, progress.clone())
        .await
        .map_err(|error| error.to_string());
    // Dropping the last sender ends the consumer, so every progress event is written before the
    // turn settles and nothing can overwrite the settled turn afterwards.
    drop(progress);
    let usage = match consumer.await {
        Ok(usage) => usage,
        Err(error) => {
            tracing::error!(%conversation_id, %error, "progress writer stopped");
            None
        }
    };
    let provider = run_span::provider_name(
        &agent.manifest().id,
        outcome
            .as_ref()
            .ok()
            .map(|response| response.agent.as_str()),
        crate::settings::read(&state.inner.settings_path)
            .selected
            .as_deref(),
    );
    let record = run_span::RunRecord {
        conversation: &conversation_id,
        provider: &provider,
        start_ms: started_ms,
        end_ms: run_span::now_ms(),
        usage,
        error: outcome.as_ref().err().map(String::as_str),
        member: None,
    };
    record_run_span(&state, &record).await;
    let now = crate::time::now_iso();
    // A run in a task's worktree is the task's work: once it is saved, the task waits for review.
    let task_run = root.is_some() && !request.task_key.is_empty();
    match outcome {
        Ok(mut response) => {
            let provider = response.agent.clone();
            if record_run(&state, &provider, &request, &mut response, root)
                .await
                .is_err()
            {
                let failure = "the run finished but could not be saved";
                settle_failure(&state, &conversation_id, failure, &now).await;
            } else if task_run {
                let moved = crate::routes::mark_in_review(&state, &request.task_key).await;
                if moved.is_err() {
                    tracing::warn!(%conversation_id, "could not move the task to review");
                } else if request.trust == fluid_core::TrustMode::Auto {
                    open_auto_request(&state, &conversation_id, &request.task_key).await;
                }
            }
        }
        Err(error) => settle_failure(&state, &conversation_id, &error, &now).await,
    }
}

/// Files the run's own span with the conversation's traces, when session tracing is on.
async fn record_run_span(state: &crate::AppState, record: &run_span::RunRecord<'_>) {
    if record.conversation.is_empty()
        || !crate::settings::read(&state.inner.settings_path).session_tracing
    {
        return;
    }
    let span = run_span::run_span(record);
    let id = crate::session_traces::safe_id(record.conversation);
    if let Err(error) = state.inner.traces.lock().await.append(&id, &[span]) {
        tracing::warn!(conversation_id = %record.conversation, %error, "could not record the run span");
    }
}

/// Applies progress to the pending turn in batches: whatever arrived while one batch was written
/// goes into the next, so a fast CLI costs one file write per batch, not one per line.
async fn show_progress(
    state: crate::AppState,
    conversation_id: String,
    mut receiver: tokio::sync::mpsc::UnboundedReceiver<AgentEvent>,
) -> Option<fluid_core::session_graph::TokenUsage> {
    let mut progress = RunProgress::default();
    let mut recorded_session = String::new();
    while let Some(event) = receiver.recv().await {
        progress.apply(event);
        while let Ok(event) = receiver.try_recv() {
            progress.apply(event);
        }
        let written = state.inner.chat_sessions.lock().await.update_pending(
            &conversation_id,
            progress.messages(),
            progress.tools().to_vec(),
            progress.context(),
        );
        if let Err(error) = written {
            tracing::warn!(%conversation_id, %error, "could not show run progress");
        }
        if let Some(session) = progress.session().filter(|id| *id != recorded_session) {
            let saved = state
                .inner
                .chat_sessions
                .lock()
                .await
                .set_pending_session(&conversation_id, session);
            match saved {
                Ok(()) => recorded_session = session.to_string(),
                Err(error) => {
                    tracing::warn!(%conversation_id, %error, "could not record the agent session");
                }
            }
        }
    }
    progress.usage().cloned()
}

async fn settle_failure(state: &crate::AppState, conversation_id: &str, error: &str, now: &str) {
    tracing::warn!(%conversation_id, %error, "background agent run failed");
    if let Err(save) = state
        .inner
        .chat_sessions
        .lock()
        .await
        .fail(conversation_id, error, now)
    {
        tracing::error!(%conversation_id, %save, "could not settle the background run");
    }
}

fn unique_patch_id(patches: &BTreeMap<String, PatchProposal>, requested: &str) -> String {
    let base = if requested.trim().is_empty() {
        "patch"
    } else {
        requested
    };
    if !patches.contains_key(base) {
        return base.to_string();
    }
    let mut number = 1usize;
    loop {
        let candidate = format!("{base}-{number}");
        if !patches.contains_key(&candidate) {
            return candidate;
        }
        number = number.wrapping_add(1);
    }
}

pub(crate) fn new_conversation_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("chat-{nanos:x}")
}

/// An `auto` run that reached review ends with its pull request when a forge account is connected.
/// Without one the task stays in review with its branch; that is logged, never a failed run.
async fn open_auto_request(state: &crate::AppState, conversation_id: &str, task_key: &str) {
    match crate::routes::open_request(state, task_key).await {
        Ok(opened) => {
            tracing::info!(%conversation_id, url = %opened.url, "opened the pull request of an auto run");
        }
        Err(error) => {
            tracing::info!(%conversation_id, ?error, "no pull request opened for an auto run");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::{PluginHost, PluginKind, PluginManifest, PluginPermission, PluginRuntime};

    fn registry() -> Vec<PluginManifest> {
        builtin_agents()
            .iter()
            .map(|agent| agent.manifest())
            .collect()
    }

    #[test]
    fn web_view_manifest_round_trips_with_all_runtime_fields() {
        let manifest = PluginManifest {
            id: "acme-task-badges".into(),
            label: "ACME task badges".into(),
            kind: PluginKind::View,
            version: "0.1.0".into(),
            capabilities: vec!["render".into()],
            config: None,
            runtime: PluginRuntime::Web,
            host: PluginHost::Web,
            entry: "./dist/index.js".into(),
            permissions: vec![PluginPermission::TasksRead],
            slots: vec!["task.card.badge".into()],
            contract_version: 2,
        };
        manifest.validate().expect("valid manifest");
        let json = serde_json::to_string(&manifest).expect("serialize");
        for field in [
            "\"runtime\":\"web\"",
            "\"host\":\"web\"",
            "\"entry\":\"./dist/index.js\"",
            "\"permissions\":[\"tasks:read\"]",
            "\"slots\":[\"task.card.badge\"]",
            "\"contractVersion\":2",
        ] {
            assert!(json.contains(field), "missing {field} in {json}");
        }
        let decoded: PluginManifest = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(decoded, manifest);
    }

    #[test]
    fn advertised_manifests_round_trip_with_runtime_metadata() {
        let manifests = registry();
        assert_eq!(manifests.len(), 4);
        for manifest in &manifests {
            manifest.validate().expect("valid manifest");
            let json = serde_json::to_string(manifest).expect("serialize");
            assert!(json.contains("\"runtime\""), "{json}");
            assert!(json.contains("\"host\""), "{json}");
            assert!(json.contains("\"permissions\""), "{json}");
            assert!(json.contains("\"contractVersion\""), "{json}");
            let decoded: PluginManifest = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(&decoded, manifest);
        }
        assert_eq!(manifests[0].id, FLUID_ID);
        assert_eq!(manifests[1].id, FAKE_ID);
        assert_eq!(manifests[1].runtime, PluginRuntime::Native);
        assert!(manifests[1].permissions.is_empty());
        for manifest in [&manifests[0], &manifests[2], &manifests[3]] {
            assert_eq!(
                (manifest.runtime, manifest.host),
                (PluginRuntime::Process, PluginHost::Server)
            );
            assert_eq!(
                manifest.permissions,
                vec![PluginPermission::ProcessSpawn, PluginPermission::NetworkOut]
            );
            assert!(!manifest.entry.trim().is_empty() && manifest.slots.is_empty());
        }
    }

    #[test]
    fn build_resolves_every_advertised_id() {
        let path = Path::new("/tmp/fluid-agent-build-settings.json");
        let ids = registry()
            .into_iter()
            .map(|manifest| manifest.id)
            .collect::<Vec<_>>();
        for id in ids {
            assert!(build(&id, path, None).is_some(), "missing adapter for {id}");
        }
        assert!(build("unknown", path, None).is_none());
    }
}
