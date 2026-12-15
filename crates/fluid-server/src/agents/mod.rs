//! Agent adapters behind the pure `fluid_core::AgentPort` seam.
//!
//! Every agent run is one Agent Client Protocol session over a local agent command (ADR-0054).
//! In the main checkout an agent never writes repository files: it returns patch proposals, and the
//! edit plugin applies patches. Only in a task worktree, in `ask` or
//! `auto` trust, may the agent edit files and run checks there (ADR-0040).

mod access;
mod acp;
mod builtin;
mod configured;
pub(crate) mod fake;
mod resolve;
#[cfg(test)]
mod resolve_tests;
pub(crate) mod run_span;
mod runs;
pub(crate) mod tool_servers;
mod tools_port;

pub(crate) use access::Workdir;
pub(crate) use acp::{NOT_CONFINABLE, answer_question};
pub(crate) use builtin::builtin_agents;
pub(crate) use configured::{
    ConfiguredAgent, LINK_ESCAPES_PLUGIN_DIR, escapes_through_link, in_plugin_dir, manifest_command,
};
pub(crate) use fake::FakeAgent;
pub(crate) use resolve::{RunContext, check_default, for_run};
pub(crate) use runs::{has_active_runs, stop_run};
pub(crate) use tools_port::{ConfiguredTools, builtin_tools};

use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use fluid_core::{AgentEvent, AgentPort, AgentProgress, AgentResponse, PatchProposal, RunProgress};

pub(crate) const FAKE_ID: &str = "fake";

/// A command that runs the scripted ACP test agent (`fixtures/acp/fake_agent.py`) in `mode`, for
/// tests that need a real run through the adapter. Needs `python3`.
#[cfg(test)]
pub(crate) fn scripted_agent_command(mode: &str) -> String {
    format!(
        "python3 {}/fixtures/acp/fake_agent.py {mode}",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// Registers proposed patches with the edit plugin, then records the run in the durable transcript
/// and the session index. A worktree root makes apply target the task worktree.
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
/// response, or with the failure, so the transcript never stays pending. `root` makes apply target a
/// task worktree; `None` is the active project.
pub(crate) async fn settle_background_run(
    state: crate::AppState,
    agent: Arc<dyn AgentPort>,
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
    record_model(&state, &conversation_id, &agent.manifest().id, &request).await;
    let started_ms = run_span::now_ms();
    let started_at = crate::time::now_iso();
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
    );
    let record = run_span::RunRecord {
        conversation: &conversation_id,
        provider: &provider,
        start_ms: started_ms,
        end_ms: run_span::now_ms(),
        usage: usage.clone(),
        error: outcome.as_ref().err().map(String::as_str),
        member: None,
    };
    record_run_span(&state, &record).await;
    let ended_at = crate::time::now_iso();
    let now = ended_at.clone();
    // A run in a task's worktree is the task's work: once it is saved, the task waits for review.
    let task_run = root.is_some() && !request.task_key.is_empty();
    match outcome {
        Ok(mut response) => {
            // The session keeps the plugin id it started with: the agent's own self-reported name
            // ("implementer", "local:2") would change the card's label after the run settles.
            let agent_id = agent.manifest().id;
            let saved = record_run(&state, &agent_id, &request, &mut response, root).await;
            if saved.is_err() {
                let failure = "the run finished but could not be saved";
                settle_failure(&state, &conversation_id, failure, &now).await;
            }
            // Stamped before any post-processing (opening a review can take seconds), so the
            // measures cover the run alone and land before a next turn can start.
            let measure = TurnMeasure {
                usage,
                started_at: &started_at,
                ended_at: &ended_at,
            };
            stamp_turn(&state, &conversation_id, measure).await;
            if saved.is_ok() && task_run {
                let moved = crate::routes::mark_in_review(&state, &request.task_key).await;
                if moved.is_err() {
                    tracing::warn!(%conversation_id, "could not move the task to review");
                } else if request.trust == fluid_core::TrustMode::Auto {
                    open_auto_request(&state, &conversation_id, &request.task_key).await;
                }
            }
        }
        Err(error) => {
            settle_failure(&state, &conversation_id, &error, &now).await;
            let measure = TurnMeasure {
                usage,
                started_at: &started_at,
                ended_at: &ended_at,
            };
            stamp_turn(&state, &conversation_id, measure).await;
        }
    }
}

struct TurnMeasure<'a> {
    usage: Option<fluid_core::session_graph::TokenUsage>,
    started_at: &'a str,
    ended_at: &'a str,
}

/// Stamps the turn a run just settled with what the run measured (#369).
async fn stamp_turn(state: &crate::AppState, conversation_id: &str, measure: TurnMeasure<'_>) {
    let stamped = state.inner.chat_sessions.lock().await.set_turn_measure(
        conversation_id,
        measure.usage,
        measure.started_at,
        measure.ended_at,
    );
    if let Err(error) = stamped {
        tracing::warn!(%conversation_id, %error, "could not record the turn's usage");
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
        let observed_at = crate::time::now_iso();
        progress.stamp_new_tools(&observed_at);
        progress.stamp_settled_tools(&observed_at);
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

/// Names the model of a run that chose none in the chat: the provider's saved one (#330).
async fn record_model(
    state: &crate::AppState,
    conversation_id: &str,
    agent_id: &str,
    request: &fluid_core::AgentRequest,
) {
    if request.model.is_some() || conversation_id.is_empty() {
        return;
    }
    let settings = crate::settings::read(&state.inner.settings_path);
    let Some(model) = saved_model(&settings, agent_id) else {
        return;
    };
    let saved = state
        .inner
        .chat_sessions
        .lock()
        .await
        .set_pending_model(conversation_id, model);
    if let Err(error) = saved {
        tracing::warn!(%conversation_id, %error, "could not record the run's model");
    }
}

/// The model saved for the provider behind an agent: choices are keyed by provider id ("claude"),
/// not by the agent's plugin id ("claude-code").
fn saved_model<'a>(
    settings: &'a crate::settings::model::GeneralSettings,
    agent_id: &str,
) -> Option<&'a String> {
    let provider = crate::settings::model::agent_provider(agent_id).unwrap_or(agent_id);
    settings.model_choices.get(provider)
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

    #[test]
    fn the_saved_model_is_found_through_the_agents_provider() {
        let mut settings = crate::settings::model::GeneralSettings::default();
        settings
            .model_choices
            .insert("claude".into(), "opus".into());
        assert_eq!(
            saved_model(&settings, "claude-code").map(String::as_str),
            Some("opus")
        );
        assert_eq!(saved_model(&settings, "codex"), None);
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
            consumes: Vec::new(),
            inspect: None,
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
        let manifests: Vec<PluginManifest> = builtin_agents()
            .iter()
            .map(|agent| agent.manifest())
            .collect();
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
        assert_eq!(manifests[0].id, FAKE_ID);
        assert_eq!(manifests[0].runtime, PluginRuntime::Native);
        assert!(manifests[0].permissions.is_empty());
        for manifest in &manifests[1..] {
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
}
