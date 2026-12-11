use super::*;
use crate::routes::now::{
    aggregate,
    tests::{fleet_session, inputs, patch, session_with_patch},
};

fn question(id: &str, since: Option<&str>, unblocks: usize) -> NeedsYouItem {
    NeedsYouItem::Question {
        session_id: id.into(),
        task_key: "local:1".into(),
        title: id.into(),
        question: "Which?".into(),
        unblocks,
        since: since.map(str::to_string),
    }
}

fn review(key: &str, since: Option<&str>, unblocks: usize) -> NeedsYouItem {
    NeedsYouItem::TaskInReview {
        task_key: key.into(),
        title: key.into(),
        unblocks,
        since: since.map(str::to_string),
    }
}

fn ids(items: &[NeedsYouItem]) -> Vec<String> {
    items.iter().map(|i| i.tie().1.to_string()).collect()
}

#[test]
fn most_unblocked_first_then_oldest_then_undated_then_tie_break() {
    let mut items = vec![
        question("young", Some("2026-12-02T00:00:00Z"), 1),
        review("local:9", None, 1),
        question("old", Some("2026-12-01T00:00:00Z"), 1),
        review("local:3", Some("2026-12-01T00:00:00Z"), 3),
        question("b-same", Some("2026-12-01T00:00:00Z"), 1),
        review("local:1", Some("2026-12-01T00:00:00Z"), 0),
    ];
    order(&mut items);
    assert_eq!(
        ids(&items),
        ["local:3", "b-same", "old", "young", "local:9", "local:1"]
    );
}

#[test]
fn a_patch_holding_two_sessions_outranks_a_question() {
    let mut a = session_with_patch();
    a.id = "a".into();
    let mut b = session_with_patch();
    b.id = "b".into();
    let asking = fleet_session("asking", true, true);
    let sessions = [asking, a, b];
    let patches = [patch("edit-1", "local:12")];
    let mut input = inputs(&[], None, &patches);
    input.sessions = &sessions;
    let list = aggregate(input, |_| None).needs_you;
    assert_eq!(list.count, 2);
    assert!(matches!(
        &list.items[0],
        NeedsYouItem::Patch { patch_id, unblocks: 2, .. } if patch_id == "edit-1"
    ));
    assert!(matches!(
        &list.items[1],
        NeedsYouItem::Question { session_id, question, unblocks: 1, .. }
            if session_id == "asking" && question.is_empty()
    ));
}

#[test]
fn a_failed_run_is_not_an_item_and_does_not_count_for_its_patch() {
    let mut session = session_with_patch();
    let turn = session.turns.last_mut().expect("turn");
    turn.messages = vec![format!("{} boom", fluid_core::RUN_FAILED_PREFIX)];
    let sessions = [session];
    let patches = [patch("edit-1", "local:12")];
    let mut input = inputs(&[], None, &patches);
    input.sessions = &sessions;
    let list = aggregate(input, |_| None).needs_you;
    assert_eq!(list.count, 1);
    assert!(matches!(
        &list.items[0],
        NeedsYouItem::Patch { unblocks: 0, .. }
    ));
}

#[test]
fn an_applied_patch_leaves_the_list_and_a_review_task_enters_it() {
    let session = session_with_patch();
    let sessions = [session];
    let patches = [patch("edit-1", "local:12")];
    let applied = ["edit-1".to_string()].into();
    let mut task = fluid_core::Task::local(7, "Review me", "2026-12-01T00:00:00Z");
    task.status = TaskStatus::InReview;
    let tasks = [task];
    let mut input = inputs(&tasks, None, &patches);
    input.sessions = &sessions;
    input.applied = &applied;
    let list = aggregate(input, |_| None).needs_you;
    assert_eq!(list.count, 1);
    assert!(matches!(
        &list.items[0],
        NeedsYouItem::TaskInReview { task_key, unblocks: 0, .. } if task_key == "local:7"
    ));
}

#[test]
fn empty_state_has_an_empty_list() {
    let list = aggregate(inputs(&[], None, &[]), |_| None).needs_you;
    assert_eq!((list.count, list.items.len()), (0, 0));
}
