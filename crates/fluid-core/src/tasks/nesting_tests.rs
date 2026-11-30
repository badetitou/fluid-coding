use super::*;

fn task(number: u64, status: TaskStatus, parent: Option<u64>) -> Task {
    let mut task = Task::local(number, format!("Task {number}"), "2026-01-01T00:00:00Z");
    task.status = status;
    task.parent = parent.map(|n| format!("local:{n}"));
    task
}

#[test]
fn a_parent_lists_children_by_number_with_counts() {
    let tasks = [
        task(1, TaskStatus::Todo, None),
        task(4, TaskStatus::Done, Some(1)),
        task(2, TaskStatus::InProgress, Some(1)),
        task(3, TaskStatus::InReview, Some(1)),
        task(5, TaskStatus::Todo, Some(1)),
    ];
    let index = NestingIndex::build(&tasks);
    let nesting = index.nesting(&tasks[0]);
    let numbers: Vec<_> = nesting.child_items.iter().map(|c| c.number).collect();
    assert_eq!(numbers, vec![Some(2), Some(3), Some(4), Some(5)]);
    assert_eq!(
        nesting.child_counts,
        Some(ChildCounts {
            total: 4,
            done: 1,
            in_progress: 2
        })
    );
    assert_eq!(nesting.parent_title, None);
}

#[test]
fn a_child_carries_its_parent_title_and_status() {
    let tasks = [
        task(1, TaskStatus::InProgress, None),
        task(2, TaskStatus::Todo, Some(1)),
    ];
    let nesting = NestingIndex::build(&tasks).nesting(&tasks[1]);
    assert_eq!(nesting.parent_title.as_deref(), Some("Task 1"));
    assert_eq!(nesting.parent_status, Some(TaskStatus::InProgress));
    assert!(nesting.child_items.is_empty());
    assert_eq!(nesting.child_counts, None);
}

#[test]
fn a_flat_task_and_an_empty_parent_have_no_counts() {
    let tasks = [task(1, TaskStatus::Todo, None)];
    let nesting = NestingIndex::build(&tasks).nesting(&tasks[0]);
    assert_eq!(nesting, TaskNesting::default());
}

#[test]
fn an_off_board_parent_leaves_the_title_unset() {
    let tasks = [task(2, TaskStatus::Todo, Some(99))];
    let nesting = NestingIndex::build(&tasks).nesting(&tasks[0]);
    assert_eq!(nesting.parent_title, None);
    assert_eq!(nesting.parent_status, None);
}

#[test]
fn archived_children_are_not_listed_or_counted() {
    let tasks = [
        task(1, TaskStatus::Todo, None),
        task(2, TaskStatus::Archived, Some(1)),
        task(3, TaskStatus::Done, Some(1)),
    ];
    let nesting = NestingIndex::build(&tasks).nesting(&tasks[0]);
    assert_eq!(nesting.child_items.len(), 1);
    assert_eq!(nesting.child_counts.map(|c| c.total), Some(1));
}

#[test]
fn the_listed_children_are_capped_but_the_total_stays_honest() {
    let mut tasks = vec![task(1, TaskStatus::Todo, None)];
    for n in 2..=(MAX_LISTED_CHILDREN as u64 + 10) {
        tasks.push(task(n, TaskStatus::Done, Some(1)));
    }
    let nesting = NestingIndex::build(&tasks).nesting(&tasks[0]);
    assert_eq!(nesting.child_items.len(), MAX_LISTED_CHILDREN);
    assert_eq!(
        nesting.child_counts.map(|c| c.total),
        Some(MAX_LISTED_CHILDREN + 9)
    );
}

#[test]
fn nesting_serializes_flat_and_only_when_present() {
    let mut parent = task(1, TaskStatus::Todo, None);
    assert!(
        serde_json::to_value(&parent)
            .unwrap()
            .get("childCounts")
            .is_none()
    );
    parent.nesting.child_counts = Some(ChildCounts {
        total: 2,
        done: 1,
        in_progress: 0,
    });
    let json = serde_json::to_value(&parent).unwrap();
    assert_eq!(json["childCounts"]["inProgress"], 0);
    assert!(json.get("nesting").is_none());
}
