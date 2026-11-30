//! A background agent turn: progress streamed into the pending turn, the run span recorded, then
//! the answer or the failure saved.

use std::{path::PathBuf, sync::Arc};

use fluid_core::{AgentEvent, AgentPort, AgentProgress, RunProgress};

use super::{record_run, run_span};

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
    // A run in a task's worktree is the task's work: once it is saved, the task waits for review.
    let task_run = root.is_some() && !request.task_key.is_empty();
    if run_turn(&state, agent.as_ref(), &request, root, None)
        .await
        .is_some()
        && task_run
    {
        move_to_review(&state, &request).await;
    }
}

/// Once a task's run is saved, the task waits for review.
pub(super) async fn move_to_review(state: &crate::AppState, request: &fluid_core::AgentRequest) {
    if crate::routes::mark_in_review(state, &request.task_key)
        .await
        .is_err()
    {
        let conversation_id = request.conversation_id.as_deref().unwrap_or_default();
        tracing::warn!(%conversation_id, "could not move the task to review");
    }
}

/// Runs one pending turn to its end: streams its progress, records its run span (tagged with the
/// team member, if any), then saves the answer or the failure. Returns the saved answer's text, or
/// `None` when the run failed or could not be saved.
pub(super) async fn run_turn(
    state: &crate::AppState,
    agent: &dyn AgentPort,
    request: &fluid_core::AgentRequest,
    root: Option<PathBuf>,
    member: Option<run_span::MemberTag<'_>>,
) -> Option<String> {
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
        .run_with_progress(request, progress.clone())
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
        member,
    };
    record_run_span(state, &record).await;
    let now = crate::time::now_iso();
    match outcome {
        Ok(mut response) => {
            let provider = response.agent.clone();
            if record_run(state, &provider, request, &mut response, root)
                .await
                .is_err()
            {
                let failure = "the run finished but could not be saved";
                settle_failure(state, &conversation_id, failure, &now).await;
                return None;
            }
            Some(response.messages.join("\n"))
        }
        Err(error) => {
            settle_failure(state, &conversation_id, &error, &now).await;
            None
        }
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

pub(super) async fn settle_failure(
    state: &crate::AppState,
    conversation_id: &str,
    error: &str,
    now: &str,
) {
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
