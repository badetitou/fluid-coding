//! Global autowork queue (workflow step 4.2). When no agent runs anywhere in the app, the next
//! task marked `autowork` is started in its isolated worktree. One agent slot for the whole app.

use std::time::Duration;

use fluid_core::{TaskStatus, TaskStore};

use crate::{AppState, agents, routes};

/// How often the queue is checked. Kept short enough to feel responsive, long enough to stay quiet.
const POLL_INTERVAL: Duration = Duration::from_secs(120);

/// Settles chat turns that a previous server process left pending. Without this, `has_pending_turn`
/// would block the queue for good, since nothing else settles those turns after a restart.
pub(crate) fn settle_interrupted_turns(state: &AppState) {
    let Ok(store) = state.inner.chat_sessions.try_lock() else {
        tracing::warn!("could not settle interrupted chat turns: chat store busy at startup");
        return;
    };
    match store.settle_interrupted(&crate::time::now_iso()) {
        Ok(0) => {}
        Ok(count) => tracing::info!(count, "settled chat turns interrupted by a restart"),
        Err(error) => tracing::warn!(error = ?error, "could not settle interrupted chat turns"),
    }
}

/// Starts the background polling loop. It runs for the lifetime of the server process.
pub(crate) fn spawn(state: AppState) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(POLL_INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if let Err(error) = tick(&state).await {
                tracing::warn!(error = ?error, "autowork queue tick failed");
            }
        }
    });
}

async fn tick(state: &AppState) -> Result<(), crate::error::ApiError> {
    if agents::has_active_runs() {
        return Ok(());
    }
    if state.inner.chat_sessions.lock().await.has_pending_turn()? {
        return Ok(());
    }
    crate::autowork_stacked::finish_stacked_parents(state).await;
    if start_stacked_child(state).await? {
        return Ok(());
    }
    let Some(task_key) = next_autowork_task(state).await else {
        return Ok(());
    };
    // Recheck under the same conditions right before starting; start is best-effort.
    if agents::has_active_runs() || state.inner.chat_sessions.lock().await.has_pending_turn()? {
        return Ok(());
    }
    tracing::info!(task = %task_key, "autowork queue starting task");
    match routes::start_task_by_key(state.clone(), &task_key).await {
        Ok(started) => {
            tracing::info!(task = %task_key, conversation = %started.conversation_id, "autowork task started");
        }
        Err(error) => {
            tracing::warn!(task = %task_key, error = ?error, "autowork could not start task");
        }
    }
    Ok(())
}

/// Starts the next child of a stacked parent that is In Progress. Returns true when the tick is
/// spent on the chain (started, or busy), so one tick never starts two runs. A refused start
/// returns false so the plain queue is not starved by a chain that cannot start.
async fn start_stacked_child(state: &AppState) -> Result<bool, crate::error::ApiError> {
    let picked = {
        let workspace = state.workspace().await;
        let tasks = workspace.tasks.read().await;
        crate::autowork_stacked::pick_stacked_child(&tasks)
    };
    let Some((parent, next)) = picked else {
        return Ok(false);
    };
    // The same recheck as for a plain task: one agent slot for the whole app.
    if agents::has_active_runs() || state.inner.chat_sessions.lock().await.has_pending_turn()? {
        return Ok(true);
    }
    tracing::info!(%parent, child = %next.key, "autowork starting the next stacked child");
    match routes::start_child(state, &next, &fluid_core::TaskContext::default()).await {
        Ok(started) => {
            tracing::info!(%parent, child = %next.key, conversation = %started.conversation_id, "stacked child started");
        }
        Err(error) => {
            // A refused start (no agent, missing base) leaves the child Todo. Report false so the
            // plain queue still runs this tick; the chain retries on the next one.
            tracing::warn!(%parent, child = %next.key, error = ?error, "autowork could not start the stacked child");
            return Ok(false);
        }
    }
    Ok(true)
}

async fn next_autowork_task(state: &AppState) -> Option<String> {
    // A failed forge read still lets local tasks run; forge issues wait for the next tick.
    let forge_prefix = match routes::refresh_for_queue(state).await {
        Ok(prefix) => prefix,
        Err(error) => {
            tracing::warn!(error = ?error, "autowork could not refresh forge issues");
            None
        }
    };
    let workspace = state.workspace().await;
    let tasks = workspace.tasks.read().await;
    pick_next_autowork(&tasks, forge_prefix.as_deref())
}

/// `forge_prefix` is the active repo's issue key prefix; forge issues outside it are never queued.
fn pick_next_autowork(tasks: &TaskStore, forge_prefix: Option<&str>) -> Option<String> {
    let mut candidates = tasks
        .values()
        .filter(|task| {
            task.autowork
                && task.status == TaskStatus::Todo
                && match task.source {
                    fluid_core::TaskSource::Local => true,
                    fluid_core::TaskSource::Github | fluid_core::TaskSource::Gitlab => {
                        forge_prefix.is_some_and(|prefix| task.key.starts_with(prefix))
                    }
                }
        })
        .cloned()
        .collect::<Vec<_>>();
    candidates.sort_by(|a, b| a.number.cmp(&b.number).then_with(|| a.key.cmp(&b.key)));
    candidates.first().map(|task| task.key.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::Task;

    fn task(number: u64, status: TaskStatus, autowork: bool) -> Task {
        let mut task = Task::local(number, format!("Task {number}"), "2026-11-25T10:00:00Z");
        task.status = status;
        task.autowork = autowork;
        task
    }

    #[test]
    fn picks_first_todo_autowork_task_by_number() {
        let store = TaskStore::from_tasks([
            task(3, TaskStatus::Todo, true),
            task(1, TaskStatus::InProgress, true),
            task(2, TaskStatus::Todo, true),
            task(4, TaskStatus::Todo, false),
        ]);
        assert_eq!(pick_next_autowork(&store, None).as_deref(), Some("local:2"));
    }

    #[test]
    fn ignores_done_and_non_autowork_tasks() {
        let store = TaskStore::from_tasks([
            task(1, TaskStatus::Done, true),
            task(2, TaskStatus::Todo, false),
        ]);
        assert_eq!(pick_next_autowork(&store, None), None);
    }

    fn forge_task(key: &str, status: TaskStatus, source: fluid_core::TaskSource) -> Task {
        let mut issue = task(1, status, true);
        issue.key = key.into();
        issue.source = source;
        issue
    }

    #[test]
    fn queues_an_open_forge_issue_with_no_labels_brief_or_subtasks() {
        let issue = forge_task(
            "github:o/r#1",
            TaskStatus::Todo,
            fluid_core::TaskSource::Github,
        );
        assert!(issue.labels.is_empty() && issue.body.is_empty() && issue.children.is_empty());
        let store = TaskStore::from_tasks([issue]);
        assert_eq!(
            pick_next_autowork(&store, Some("github:o/r#")).as_deref(),
            Some("github:o/r#1")
        );
    }

    #[test]
    fn never_queues_closed_forge_issues_or_other_repositories() {
        let closed = forge_task(
            "github:o/r#1",
            TaskStatus::Done,
            fluid_core::TaskSource::Github,
        );
        let other = forge_task(
            "github:x/y#2",
            TaskStatus::Todo,
            fluid_core::TaskSource::Github,
        );
        let store = TaskStore::from_tasks([closed, other]);
        assert_eq!(pick_next_autowork(&store, Some("github:o/r#")), None);
        assert_eq!(pick_next_autowork(&store, None), None);
    }
}
