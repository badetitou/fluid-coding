use super::*;
use crate::routes::test_support::get;
use TaskStatus as Status;
use axum::http::StatusCode;
use serde_json::{Value, json};

const TASKS: &str = include_str!("../../../../fixtures/contracts/tasks.json");
const SESSIONS: &str = include_str!("../../../../fixtures/contracts/chat-sessions.json");
const NOW: &str = include_str!("../../../../fixtures/contracts/now.json");

static NO_APPLIED: BTreeSet<String> = BTreeSet::new();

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
        sessions: latest.map(std::slice::from_ref).unwrap_or(&[]),
        tasks,
        patches,
        applied: &NO_APPLIED,
        warnings: &[],
        errors: Vec::new(),
    }
}

/// The fixture session whose latest turn proposed `edit-1`.
fn session_with_patch() -> ChatSession {
    let mut sessions: Vec<ChatSession> = serde_json::from_str(SESSIONS).expect("sessions");
    let mut session = sessions.remove(0);
    if let Some(turn) = session.turns.last_mut() {
        turn.patches = vec![patch("edit-1", "local:12")];
    }
    session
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
    assert!(now.errors.is_empty());
}

#[test]
fn session_with_task_key_links_the_task_and_waits_on_its_patch() {
    let session = session_with_patch();
    let tasks = tasks();
    let patches = [patch("edit-1", "local:12")];
    let now = aggregate(inputs(&tasks, Some(&session), &patches), |key| {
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
fn agent_is_done_when_its_latest_turn_proposed_nothing_pending() {
    let sessions: Vec<ChatSession> = serde_json::from_str(SESSIONS).expect("sessions");
    let tasks = tasks();
    // A pending patch for the same task, but not proposed by this session's latest turn.
    let patches = [patch("edit-9", "local:12")];
    let now = aggregate(inputs(&tasks, sessions.first(), &patches), |_| None);
    assert_eq!(now.current_agent.expect("agent").status, AgentStatus::Done);
}

#[test]
fn a_pending_latest_turn_is_running_not_done() {
    let mut session = session_with_patch();
    session.turns.last_mut().expect("turn").patches.clear();
    session.turns.last_mut().expect("turn").pending = true;
    let tasks = tasks();
    let now = aggregate(inputs(&tasks, Some(&session), &[]), |_| None);
    assert_eq!(
        now.current_agent.expect("agent").status,
        AgentStatus::Running
    );
}

#[test]
fn applied_patch_is_not_pending_and_the_agent_stops_waiting() {
    let session = session_with_patch();
    let tasks = tasks();
    let patches = [patch("edit-1", "local:12")];
    let applied = BTreeSet::from(["edit-1".to_string()]);
    let mut input = inputs(&tasks, Some(&session), &patches);
    input.applied = &applied;
    let now = aggregate(input, |_| None);
    assert_eq!(now.to_review.patches.count, 0);
    assert_eq!(now.current_agent.expect("agent").status, AgentStatus::Done);
}

#[test]
fn a_linked_task_that_is_done_or_unknown_falls_back_to_in_progress() {
    let sessions: Vec<ChatSession> = serde_json::from_str(SESSIONS).expect("sessions");
    let mut session = sessions[0].clone();
    let tasks = [
        task(7, Status::Done, None),
        task(3, Status::InProgress, None),
    ];
    session.task_key = "local:7".into();
    let now = aggregate(inputs(&tasks, Some(&session), &[]), |_| None);
    assert_eq!(now.current_task.expect("task").key, "local:3");
    session.task_key = "local:404".into();
    let now = aggregate(inputs(&tasks, Some(&session), &[]), |_| None);
    assert_eq!(now.current_task.expect("task").key, "local:3");
    assert_eq!(now.current_agent.expect("agent").task_key, "local:404");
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
    let session = session_with_patch();
    let tasks = tasks();
    let patches = [patch("edit-1", "local:12")];
    let warnings = ["unknown task status `parked` in .claude/issues/1-demo.md".to_string()];
    let mut input = inputs(&tasks, Some(&session), &patches);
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

#[tokio::test]
async fn an_unreadable_session_file_degrades_only_current_agent() {
    let dir = std::env::temp_dir().join(format!("fluid-now-{}", std::process::id()));
    let sessions = dir.join(".fluid-coding/sessions");
    std::fs::create_dir_all(&sessions).expect("dir");
    std::fs::write(sessions.join("broken.json"), "{ not json").expect("write");
    let state = AppState::try_new_in(dir.clone()).expect("state");
    let Json(now) = super::get(State(state)).await;
    assert_eq!(now.current_agent, None);
    assert_eq!(now.fleet.count, 0);
    let fields: Vec<NowField> = now.errors.iter().map(|error| error.field).collect();
    assert_eq!(fields, [NowField::CurrentAgent, NowField::Fleet]);
    assert!(now.next_task.is_some(), "other sections still served");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_pending_patch_carries_the_branch_of_its_task() {
    let task_row = task(12, Status::InReview, None);
    let patches = [patch("edit-1", &task_row.key)];
    let now = aggregate(
        inputs(std::slice::from_ref(&task_row), None, &patches),
        |_| None,
    );
    let item = &now.to_review.patches.items[0];
    assert_eq!(
        item.branch.as_deref(),
        Some(branch_name(&task_row).as_str())
    );
}

fn fleet_session(id: &str, pending: bool, question: bool) -> ChatSession {
    let mut session = session_with_patch();
    session.id = id.to_string();
    let turn = session.turns.last_mut().expect("turn");
    turn.patches.clear();
    turn.pending = pending;
    turn.tools = if question {
        serde_json::from_value(json!([{
            "id": "t", "name": "question", "summary": "", "status": "running",
            "position": 0, "question": { "id": "q", "items": [] },
        }]))
        .expect("tools")
    } else {
        Vec::new()
    };
    session
}

#[test]
fn fleet_lists_each_session_with_its_run_state() {
    use fluid_core::ChatRunState as State;
    let sessions = [
        fleet_session("running", true, false),
        fleet_session("asking", true, true),
        fleet_session("idle", false, false),
        session_with_patch(),
    ];
    let patches = [patch("edit-1", "local:12")];
    let mut input = inputs(&[], None, &patches);
    input.sessions = &sessions;
    let fleet = aggregate(input, |_| None).fleet;
    assert_eq!(fleet.count, 4);
    let states: Vec<_> = fleet.items.iter().map(|a| a.run_state).collect();
    assert_eq!(
        states,
        [State::Running, State::Waiting, State::Idle, State::Waiting]
    );
    let asking: Vec<bool> = fleet.items.iter().map(|a| a.question_pending).collect();
    assert_eq!(asking, [false, true, false, false]);
    assert_eq!(fleet.items[3].last_activity_at, "2026-11-25T10:05:00Z");
}

#[test]
fn an_applied_patch_stops_the_fleet_entry_waiting() {
    let sessions = [session_with_patch()];
    let patches = [patch("edit-1", "local:12")];
    let applied: BTreeSet<String> = ["edit-1".to_string()].into();
    let mut input = inputs(&[], None, &patches);
    input.sessions = &sessions;
    input.applied = &applied;
    let fleet = aggregate(input, |_| None).fleet;
    assert_eq!(fleet.items[0].run_state, fluid_core::ChatRunState::Idle);
}

/// Cost of the fleet with 50 sessions; run with `--nocapture` to read the number.
#[test]
fn fleet_of_fifty_sessions_is_cheap() {
    let sessions: Vec<ChatSession> = (0..50)
        .map(|n| fleet_session(&format!("s{n}"), n % 3 == 0, n % 6 == 0))
        .collect();
    let started = std::time::Instant::now();
    let runs = 1000;
    for _ in 0..runs {
        let fleet = super::fleet(&sessions, &[], &NO_APPLIED);
        assert_eq!(fleet.count, 50);
    }
    let per_call = started.elapsed() / runs;
    eprintln!("fleet(50 sessions): {per_call:?} per call");
    assert!(per_call < std::time::Duration::from_millis(5));
}
