//! The autowork tick for stacked parents (ADR-0083): the next child of an In Progress stacked
//! parent. The decision is the pure `fluid_core::next_child`; the tick starts what it returns.

use fluid_core::{
    NextChild, Orchestration, TaskSource, TaskStatus, TaskStore, chain_complete, next_child,
};

use crate::routes::children_of;

/// The next chain child of the first stacked local parent that is In Progress, with its parent key.
/// A parent whose chain is busy, blocked or finished yields nothing: a failed or abandoned child
/// stops the chain until the user acts.
pub(crate) fn pick_stacked_child(tasks: &TaskStore) -> Option<(String, NextChild)> {
    let mut parents = tasks
        .values()
        .filter(|task| {
            task.orchestration == Orchestration::Stacked
                && task.status == TaskStatus::InProgress
                && task.source == TaskSource::Local
        })
        .collect::<Vec<_>>();
    parents.sort_by(|a, b| a.number.cmp(&b.number).then_with(|| a.key.cmp(&b.key)));
    parents.into_iter().find_map(|parent| {
        let children = children_of(tasks, &parent.key);
        next_child(&children, &[]).map(|next| (parent.key.clone(), next))
    })
}

/// Keys of stacked local parents that are In Progress with a finished chain: they move to In Review.
pub(crate) fn complete_stacked_parents(tasks: &TaskStore) -> Vec<String> {
    let mut keys = tasks
        .values()
        .filter(|task| {
            task.orchestration == Orchestration::Stacked
                && task.status == TaskStatus::InProgress
                && task.source == TaskSource::Local
                && chain_complete(&children_of(tasks, &task.key))
        })
        .map(|task| (task.number, task.key.clone()))
        .collect::<Vec<_>>();
    keys.sort();
    keys.into_iter().map(|(_, key)| key).collect()
}

/// Moves each finished stacked parent to In Review, persisted like any local status change.
pub(crate) async fn finish_stacked_parents(state: &crate::AppState) {
    let keys = {
        let workspace = state.workspace().await;
        let tasks = workspace.tasks.read().await;
        complete_stacked_parents(&tasks)
    };
    for key in keys {
        match crate::routes::mark_in_review(state, &key).await {
            Ok(()) => {
                tracing::info!(parent = %key, "stacked chain complete, parent moved to In Review")
            }
            Err(error) => {
                tracing::warn!(parent = %key, error = ?error, "could not move the finished parent to In Review")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::Task;

    fn task(number: u64, status: TaskStatus, parent: Option<u64>) -> Task {
        let mut task = Task::local(number, format!("Task {number}"), "2026-11-25T10:00:00Z");
        task.status = status;
        task.parent = parent.map(|n| format!("local:{n}"));
        task
    }

    fn stacked(number: u64, status: TaskStatus) -> Task {
        let mut parent = task(number, status, None);
        parent.orchestration = Orchestration::Stacked;
        parent
    }

    #[test]
    fn a_stacked_parent_in_progress_starts_its_first_child() {
        let store = TaskStore::from_tasks([
            stacked(1, TaskStatus::InProgress),
            task(3, TaskStatus::Todo, Some(1)),
            task(2, TaskStatus::Todo, Some(1)),
        ]);
        let (parent, next) = pick_stacked_child(&store).expect("child");
        assert_eq!((parent.as_str(), next.key.as_str()), ("local:1", "local:2"));
        assert_eq!(next.base_branch, None);
    }

    #[test]
    fn the_next_child_builds_on_the_one_in_review() {
        let store = TaskStore::from_tasks([
            stacked(1, TaskStatus::InProgress),
            task(2, TaskStatus::InReview, Some(1)),
            task(3, TaskStatus::Todo, Some(1)),
        ]);
        let (_, next) = pick_stacked_child(&store).expect("child");
        assert_eq!(next.key, "local:3");
        assert_eq!(next.base_branch.as_deref(), Some("2-task-2"));
    }

    #[test]
    fn a_busy_chain_starts_nothing() {
        let store = TaskStore::from_tasks([
            stacked(1, TaskStatus::InProgress),
            task(2, TaskStatus::InProgress, Some(1)),
            task(3, TaskStatus::Todo, Some(1)),
        ]);
        assert_eq!(pick_stacked_child(&store), None);
    }

    #[test]
    fn a_chain_waits_behind_a_predecessor_that_is_not_in_review_or_done() {
        // Child 2 is the first Todo; child 3 must not jump ahead of it.
        let store = TaskStore::from_tasks([
            stacked(1, TaskStatus::InProgress),
            task(2, TaskStatus::Todo, Some(1)),
            task(3, TaskStatus::Todo, Some(1)),
        ]);
        // The first Todo child is the one that starts, never a later one.
        assert_eq!(
            pick_stacked_child(&store).map(|(_, n)| n.key),
            Some("local:2".into())
        );
    }

    #[test]
    fn parents_that_are_off_or_not_in_progress_are_ignored() {
        let mut off = task(1, TaskStatus::InProgress, None);
        off.orchestration = Orchestration::Off;
        let store = TaskStore::from_tasks([
            off,
            stacked(4, TaskStatus::Todo),
            task(2, TaskStatus::Todo, Some(1)),
            task(5, TaskStatus::Todo, Some(4)),
        ]);
        assert_eq!(pick_stacked_child(&store), None);
    }

    #[test]
    fn only_a_stacked_in_progress_parent_with_a_finished_chain_completes() {
        let mut off = task(10, TaskStatus::InProgress, None);
        off.orchestration = Orchestration::Off;
        let store = TaskStore::from_tasks([
            stacked(1, TaskStatus::InProgress),
            task(2, TaskStatus::Done, Some(1)),
            task(3, TaskStatus::InReview, Some(1)),
            task(4, TaskStatus::Archived, Some(1)),
            stacked(5, TaskStatus::InProgress),
            task(6, TaskStatus::Done, Some(5)),
            task(7, TaskStatus::Todo, Some(5)),
            stacked(8, TaskStatus::InProgress),
            task(9, TaskStatus::InProgress, Some(8)),
            off,
            task(11, TaskStatus::Done, Some(10)),
        ]);
        assert_eq!(
            complete_stacked_parents(&store),
            vec!["local:1".to_string()]
        );
    }
}
