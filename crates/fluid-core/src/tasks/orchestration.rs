//! Parent-task orchestration (ADR-0083). Pure: given a parent's children, decide which child starts
//! next and which branch it builds on. No I/O; the server acts on the decision.

use super::model::{Task, TaskStatus};
use super::providers::branch_name;

/// The next child to start. `base_branch` is `None` for the first child (the parent's base, e.g. main).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextChild {
    pub key: String,
    pub base_branch: Option<String>,
}

/// Children in chain order: `order` keys first (in that order), the rest by issue number then key.
/// Archived children are left out.
pub fn ordered_children<'a>(children: &'a [Task], order: &[String]) -> Vec<&'a Task> {
    let mut live: Vec<&Task> = children
        .iter()
        .filter(|task| task.status != TaskStatus::Archived)
        .collect();
    live.sort_by(|a, b| {
        let rank = |task: &Task| order.iter().position(|key| *key == task.key);
        let by_number =
            (a.number.unwrap_or(u64::MAX), &a.key).cmp(&(b.number.unwrap_or(u64::MAX), &b.key));
        match (rank(a), rank(b)) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => by_number,
        }
    });
    live
}

/// The child to start now, or `None` when the chain is empty, finished, busy (a child is in
/// progress) or blocked (the first `Todo` child's predecessor is not yet `InReview` or `Done`).
pub fn next_child(children: &[Task], order: &[String]) -> Option<NextChild> {
    let chain = ordered_children(children, order);
    if chain.iter().any(|t| t.status == TaskStatus::InProgress) {
        return None;
    }
    let index = chain.iter().position(|t| t.status == TaskStatus::Todo)?;
    let base_branch = match index.checked_sub(1).map(|i| chain[i]) {
        None => None,
        Some(prev) if matches!(prev.status, TaskStatus::InReview | TaskStatus::Done) => {
            Some(prev.branch.clone().unwrap_or_else(|| branch_name(prev)))
        }
        Some(_) => return None,
    };
    Some(NextChild {
        key: chain[index].key.clone(),
        base_branch,
    })
}

/// True when the chain has at least one live child and every live child is `InReview` or `Done`.
/// Archived children are ignored; an empty chain is not complete.
pub fn chain_complete(children: &[Task]) -> bool {
    let chain = ordered_children(children, &[]);
    !chain.is_empty()
        && chain
            .iter()
            .all(|t| matches!(t.status, TaskStatus::InReview | TaskStatus::Done))
}

#[cfg(test)]
mod tests {
    use super::*;
    use TaskStatus::*;

    fn task(number: u64, status: TaskStatus) -> Task {
        let mut task: Task = serde_json::from_value(serde_json::json!({
            "key": format!("local:{number}"),
            "source": "local",
            "number": number,
            "title": format!("Step {number}"),
            "createdAt": "t",
            "updatedAt": "t",
        }))
        .expect("task fixture");
        task.status = status;
        task
    }

    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn empty_chain_has_no_next() {
        assert_eq!(next_child(&[], &[]), None);
    }

    #[test]
    fn first_child_is_ready_on_the_parent_base() {
        let next = next_child(&[task(2, Todo), task(1, Todo)], &[]).expect("ready");
        assert_eq!(next.key, "local:1");
        assert_eq!(next.base_branch, None);
    }

    #[test]
    fn middle_child_builds_on_the_predecessor_branch() {
        let mut first = task(1, InReview);
        first.branch = Some("feat/one".into());
        let second = task(2, Done);
        let third = task(3, Todo);
        let next = next_child(&[third.clone(), second.clone(), first], &[]).expect("ready");
        assert_eq!(next.key, "local:3");
        assert_eq!(next.base_branch, Some(branch_name(&second)));
        let again = next_child(&[task(1, Done), task(2, Todo)], &[]).expect("ready");
        assert_eq!(again.base_branch, Some("1-step-1".into()));
    }

    #[test]
    fn predecessor_branch_field_wins() {
        let mut first = task(1, InReview);
        first.branch = Some("feat/one".into());
        let next = next_child(&[first, task(2, Todo)], &[]).expect("ready");
        assert_eq!(next.base_branch, Some("feat/one".into()));
    }

    #[test]
    fn todo_predecessor_blocks_the_chain() {
        // The only startable child is the first Todo; a later Todo never jumps ahead of it.
        let chain = [task(1, Todo), task(2, Todo), task(3, Todo)];
        assert_eq!(
            next_child(&chain, &[]).map(|n| n.key),
            Some("local:1".into())
        );
        // Explicit order puts child 3 first: it starts, children 1 and 2 stay blocked behind it.
        let order = keys(&["local:3"]);
        let next = next_child(&chain, &order).expect("ready");
        assert_eq!((next.key.as_str(), next.base_branch), ("local:3", None));
    }

    #[test]
    fn busy_chain_returns_nothing() {
        assert_eq!(next_child(&[task(1, InProgress), task(2, Todo)], &[]), None);
    }

    #[test]
    fn archived_child_is_skipped() {
        let chain = [task(1, Archived), task(2, Todo)];
        let next = next_child(&chain, &[]).expect("ready");
        assert_eq!(next.key, "local:2");
        assert_eq!(next.base_branch, None);
    }

    #[test]
    fn explicit_order_overrides_numbers() {
        let chain = [task(1, Todo), task(2, Done), task(3, Todo)];
        let order = keys(&["local:2", "local:3"]);
        let next = next_child(&chain, &order).expect("ready");
        assert_eq!(next.key, "local:3");
        assert_eq!(next.base_branch, Some("2-step-2".into()));
    }

    #[test]
    fn finished_chain_has_no_next() {
        assert_eq!(next_child(&[task(1, Done), task(2, InReview)], &[]), None);
    }

    #[test]
    fn chain_complete_needs_every_live_child_in_review_or_done() {
        assert!(!chain_complete(&[]));
        assert!(!chain_complete(&[task(1, Archived)]));
        assert!(chain_complete(&[task(1, Done), task(2, InReview)]));
        assert!(!chain_complete(&[task(1, Done), task(2, Todo)]));
        assert!(!chain_complete(&[task(1, InReview), task(2, InProgress)]));
        assert!(chain_complete(&[task(1, Done), task(2, Archived)]));
    }
}
