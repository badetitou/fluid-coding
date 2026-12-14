//! The autowork tick for stacked parents (ADR-0083): the next child of an In Progress stacked
//! parent. The decision is the pure `fluid_core::next_child`; the tick starts what it returns.

use fluid_core::{NextChild, Orchestration, TaskSource, TaskStatus, TaskStore, next_child};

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
    fn the_next_child_after_a_merged_one_starts_on_the_base() {
        let store = TaskStore::from_tasks([
            stacked(1, TaskStatus::InProgress),
            task(2, TaskStatus::Done, Some(1)),
            task(3, TaskStatus::Todo, Some(1)),
        ]);
        let (_, next) = pick_stacked_child(&store).expect("child");
        assert_eq!((next.key.as_str(), next.base_branch), ("local:3", None));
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
}
