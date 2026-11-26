use super::*;
use crate::routes::test_support::get;
use axum::http::StatusCode;
use serde_json::{Value, json};

const TASKS: &str = include_str!("../../../../fixtures/contracts/tasks.json");
const SESSIONS: &str = include_str!("../../../../fixtures/contracts/chat-sessions.json");
const TAGS: &str = include_str!("../../../../fixtures/contracts/tags.json");
const NOW: &str = include_str!("../../../../fixtures/contracts/now.json");

fn tasks() -> Vec<Task> {
    serde_json::from_str(TASKS).expect("tasks fixture")
}

fn inputs<'a>(
    tasks: &'a [Task],
    latest: Option<&'a ChatSession>,
    patches: &'a [PatchProposal],
) -> NowInputs<'a> {
    NowInputs {
        latest,
        tasks,
        patches,
        checkpoints: &[],
        tags: &[],
        warnings: &[],
        errors: Vec::new(),
    }
}

fn patch(id: &str, task_key: &str) -> PatchProposal {
    serde_json::from_value(json!({
        "id": id, "taskKey": task_key, "summary": "Tighten the parser",
        "files": [{ "path": "src/parser.rs", "hunks": [], "after": "fn parse() {}\n" }],
    }))
    .expect("patch")
}

fn task(number: u64, status: TaskStatus, milestone: Option<&str>) -> Task {
    let mut task = Task::local(number, format!("Task {number}"), "2026-11-25T10:00:00Z");
    task.status = status;
    task.milestone = milestone.map(str::to_string);
    task
}

#[test]
fn empty_state_has_no_sections() {
    let now = aggregate(inputs(&[], None, &[]), |_| None);
    assert_eq!(now.current_agent, None);
    assert_eq!(now.current_task, None);
    assert_eq!(now.next_task, None);
    assert_eq!(now.to_review.patches.count, 0);
    assert_eq!(now.review_queue.proposed_tags.count, 0);
    assert!(now.errors.is_empty());
}

#[test]
fn session_with_task_key_links_the_task_and_waits_on_its_patch() {
    let sessions: Vec<ChatSession> = serde_json::from_str(SESSIONS).expect("sessions");
    let tasks = tasks();
    let patches = [patch("edit-1", "local:12")];
    let now = aggregate(inputs(&tasks, sessions.first(), &patches), |key| {
        (key == "local:12").then(|| "/wt/local-12".to_string())
    });
    let agent = now.current_agent.expect("agent");
    assert_eq!(agent.provider, "fake");
    assert_eq!(agent.status, AgentStatus::Waiting);
    assert_eq!(agent.turn_count, 1);
    let current = now.current_task.expect("task");
    assert_eq!(current.key, "local:12");
    assert_eq!(current.worktree.as_deref(), Some("/wt/local-12"));
    assert_eq!(current.branch.as_deref(), Some("12-add-task-tracking"));
}

#[test]
fn applied_patch_is_not_pending() {
    let tasks = tasks();
    let patches = [patch("edit-1", "local:12")];
    let checkpoint: Checkpoint = serde_json::from_value(json!({
        "id": "cp-1", "label": "before edit-1", "createdAt": "2026-11-25T10:06:00Z", "files": {},
    }))
    .expect("checkpoint");
    let mut input = inputs(&tasks, None, &patches);
    input.checkpoints = std::slice::from_ref(&checkpoint);
    assert_eq!(aggregate(input, |_| None).to_review.patches.count, 0);
}

#[test]
fn without_a_session_the_in_progress_task_is_current() {
    let tasks = [
        task(2, Status::InProgress, None),
        task(1, Status::InProgress, None),
    ];
    let now = aggregate(inputs(&tasks, None, &[]), |_| None);
    assert_eq!(now.current_task.expect("task").key, "local:1");
    assert_eq!(now.current_agent, None);
}

use TaskStatus as Status;

#[test]
fn next_task_orders_by_milestone_then_number() {
    let tasks = [
        task(1, Status::Todo, None),
        task(9, Status::Todo, Some("M1")),
        task(5, Status::Todo, Some("M2")),
        task(7, Status::Todo, Some("M1")),
        task(2, Status::InProgress, Some("M0")),
    ];
    let next = aggregate(inputs(&tasks, None, &[]), |_| None)
        .next_task
        .expect("next");
    assert_eq!(next.key, "local:7");
    assert_eq!(next.more_todo, 3);
}

#[test]
fn queues_cap_items_but_keep_the_count() {
    let tasks: Vec<Task> = (1..=8).map(|n| task(n, Status::InReview, None)).collect();
    let now = aggregate(inputs(&tasks, None, &[]), |_| None);
    assert_eq!(now.review_queue.in_review_tasks.count, 8);
    assert_eq!(now.review_queue.in_review_tasks.items.len(), QUEUE_ITEMS);
}

#[test]
fn matches_the_shared_fixture() {
    let sessions: Vec<ChatSession> = serde_json::from_str(SESSIONS).expect("sessions");
    let tags: Vec<TagAssignment> = serde_json::from_str(TAGS).expect("tags");
    let tasks = tasks();
    let patches = [patch("edit-1", "local:12")];
    let warnings = ["unknown task status `parked` in .claude/issues/1-demo.md".to_string()];
    let mut input = inputs(&tasks, sessions.first(), &patches);
    input.tags = &tags;
    input.warnings = &warnings;
    let now = aggregate(input, |key| {
        (key == "local:12").then(|| "/work/.fluid-coding/worktrees/local-12-1a2b3c4d".to_string())
    });
    let expected: Value = serde_json::from_str(NOW).expect("now fixture");
    assert_eq!(serde_json::to_value(&now).expect("json"), expected);
}

#[tokio::test]
async fn route_serves_the_aggregate_from_one_request() {
    let (status, body) = get("/api/now").await;
    assert_eq!(status, StatusCode::OK);
    // Other route tests record chat sessions in the shared workspace, so only the shape is fixed.
    assert!(body["currentAgent"].is_null() || body["currentAgent"]["sessionId"].is_string());
    assert!(body["nextTask"]["key"].is_string());
    assert!(body["toReview"]["patches"]["count"].is_number());
    assert_eq!(body["errors"], json!([]));
}
