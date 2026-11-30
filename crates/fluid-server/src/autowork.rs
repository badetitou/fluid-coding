//! Global autowork queue (workflow step 4.2). When no agent runs anywhere in the app, the next
//! task marked `autowork` is started in its isolated worktree. One agent slot for the whole app.

use std::time::Duration;

use fluid_core::{TaskStatus, TaskStore};

use crate::{AppState, agents, routes};

/// How often the queue is checked. Kept short enough to feel responsive, long enough to stay quiet.
const POLL_INTERVAL: Duration = Duration::from_secs(120);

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

async fn next_autowork_task(state: &AppState) -> Option<String> {
    let workspace = state.workspace().await;
    let tasks = workspace.tasks.read().await;
    pick_next_autowork(&tasks)
}

fn pick_next_autowork(tasks: &TaskStore) -> Option<String> {
    let mut candidates = tasks
        .values()
        .filter(|task| {
            task.autowork
                && task.status == TaskStatus::Todo
                && task.source == fluid_core::TaskSource::Local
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
        assert_eq!(pick_next_autowork(&store).as_deref(), Some("local:2"));
    }

    #[test]
    fn ignores_done_and_non_autowork_tasks() {
        let store = TaskStore::from_tasks([
            task(1, TaskStatus::Done, true),
            task(2, TaskStatus::Todo, false),
        ]);
        assert_eq!(pick_next_autowork(&store), None);
    }

    #[test]
    fn skips_forge_tasks_even_when_flagged() {
        let mut remote = task(1, TaskStatus::Todo, true);
        remote.key = "github:o/r#1".into();
        remote.source = fluid_core::TaskSource::Github;
        let store = TaskStore::from_tasks([remote]);
        assert_eq!(pick_next_autowork(&store), None);
    }
}
