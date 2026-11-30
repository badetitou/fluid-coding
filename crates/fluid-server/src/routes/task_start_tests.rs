use crate::{
    AppState,
    routes::{
        tasks::tests::{settled_session, start_work_workspace},
        test_support::{get_on, write_on},
    },
};
use axum::{
    Router,
    http::{Method, StatusCode},
};
use fluid_core::{ChatSession, TaskStatus, session_graph::TraceSpan};
use serde_json::{Value, json};
use std::{fs, path::Path};

/// A team of two members: the Fluid Agent (opencode → `/bin/echo` in the test settings) implements,
/// the fake agent reviews.
fn write_team(root: &Path) {
    fs::create_dir_all(root.join(".fluid")).expect("fluid dir");
    fs::write(
        root.join(".fluid/teams.json"),
        json!({ "teams": [{
            "id": "pair",
            "name": "Pair",
            "members": [
                { "id": "builder", "role": "implementer", "providerId": "fluid" },
                { "id": "checker", "role": "reviewer", "providerId": "fake", "instructions": "Review only." },
            ],
        }]})
        .to_string(),
    )
    .expect("teams");
}

async fn start(app: &Router, query: &str) -> (StatusCode, Value) {
    write_on(
        app,
        Method::POST,
        &format!("/api/tasks/local%3A1/start{query}"),
        json!({}),
    )
    .await
}

/// A team run has no pending turn between two members, so wait for the task itself to settle.
async fn in_review(state: &AppState) {
    for _ in 0..400 {
        let workspace = state.workspace().await;
        let status = workspace
            .tasks
            .read()
            .await
            .get("local:1")
            .map(|task| task.status);
        if status == Some(TaskStatus::InReview) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("the team run never moved the task to review");
}

async fn run_spans(state: &AppState) -> Vec<TraceSpan> {
    state
        .inner
        .traces
        .lock()
        .await
        .load_all()
        .expect("traces")
        .into_iter()
        .filter(crate::agents::run_span::is_run_span)
        .collect()
}

fn attribute<'a>(span: &'a TraceSpan, key: &str) -> Option<&'a str> {
    span.attributes
        .iter()
        .find(|attribute| attribute.key == key)
        .map(|attribute| attribute.value.as_str())
}

#[tokio::test]
async fn a_two_member_team_runs_both_members_in_order_and_traces_each() {
    let path = start_work_workspace();
    write_team(&path);
    let state = AppState::try_new_in(path.clone()).expect("start state");
    let app = crate::app(state.clone());

    // No `team` parameter: the project's first team runs.
    let (status, started) = start(&app, "").await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(started["team"], "pair");
    assert_eq!(started["agent"], "fluid");
    let conversation = started["conversationId"]
        .as_str()
        .expect("conversation")
        .to_string();
    in_review(&state).await;

    let session: ChatSession = settled_session(&state, &conversation).await;
    assert_eq!(
        session.team.as_ref().map(|team| team.team_id.as_str()),
        Some("pair")
    );
    assert_eq!(session.turns.len(), 2, "one turn per member");
    assert!(
        session.turns[0]
            .prompt
            .contains("`builder` (implementer), member 1 of 2")
    );
    let second = &session.turns[1].prompt;
    assert!(second.contains("`checker` (reviewer), member 2 of 2"));
    assert!(second.contains("Summary from `builder`:"));
    assert!(second.ends_with("Review only."));

    let spans = run_spans(&state).await;
    let members: Vec<_> = spans
        .iter()
        .map(|span| {
            (
                attribute(span, fluid_core::TEAM_ID_ATTRIBUTE),
                attribute(span, fluid_core::TEAM_MEMBER_ATTRIBUTE),
                span.operation.as_str(),
            )
        })
        .collect();
    assert_eq!(
        members,
        vec![
            (Some("pair"), Some("builder"), "invoke_agent"),
            (Some("pair"), Some("checker"), "invoke_agent"),
        ]
    );

    // The inspector reads the same spans back as the team's usage.
    let (status, graph) = get_on(&app, &format!("/api/session-analysis?ids={conversation}")).await;
    assert_eq!(status, StatusCode::OK, "{graph}");
    let team = &graph["sessions"][0]["team"];
    assert_eq!(team["teamName"], "Pair");
    assert_eq!(team["traced"], true);
    assert_eq!(team["members"][0]["ran"], true);
    assert_eq!(team["members"][1]["ran"], true);
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn without_a_team_the_single_agent_runs_as_before() {
    let path = start_work_workspace();
    let state = AppState::try_new_in(path.clone()).expect("start state");
    let app = crate::app(state.clone());

    let (status, started) = start(&app, "").await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(started["agent"], "fluid");
    assert!(started.get("team").is_none(), "{started}");
    let conversation = started["conversationId"].as_str().expect("conversation");
    let session = settled_session(&state, conversation).await;
    in_review(&state).await;
    assert!(session.team.is_none());
    assert_eq!(session.turns.len(), 1);
    let spans = run_spans(&state).await;
    assert_eq!(spans.len(), 1);
    assert_eq!(
        attribute(&spans[0], fluid_core::TEAM_MEMBER_ATTRIBUTE),
        None
    );
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn an_empty_team_keeps_the_single_agent_even_when_teams_exist() {
    let path = start_work_workspace();
    write_team(&path);
    let state = AppState::try_new_in(path.clone()).expect("start state");
    let app = crate::app(state.clone());

    let (status, started) = start(&app, "?team=").await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert!(started.get("team").is_none(), "{started}");
    let conversation = started["conversationId"].as_str().expect("conversation");
    let session = settled_session(&state, conversation).await;
    assert!(session.team.is_none());
    fs::remove_dir_all(path).expect("cleanup");
}

#[tokio::test]
async fn an_unknown_team_is_refused_before_any_worktree_exists() {
    let path = start_work_workspace();
    write_team(&path);
    let state = AppState::try_new_in(path.clone()).expect("start state");
    let app = crate::app(state.clone());

    let (status, error) = start(&app, "?team=nope").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{error}");
    assert!(
        error["error"]
            .as_str()
            .is_some_and(|text| text.contains("unknown team `nope`"))
    );
    assert!(!path.join(".fluid-coding/worktrees").exists());
    fs::remove_dir_all(path).expect("cleanup");
}
