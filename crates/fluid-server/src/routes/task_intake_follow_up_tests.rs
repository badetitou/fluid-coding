//! Follow-up turns: a second message continues the intake conversation, and only an idle intake one.

use std::time::Duration;

use axum::{http::StatusCode, response::IntoResponse};

use super::run_tests::{StreamingIntake, intake_request};
use super::*;
use crate::{agents, routes::test_support};

async fn wait_for_turns(
    state: &crate::AppState,
    id: &str,
    count: usize,
) -> fluid_core::ChatSession {
    for _ in 0..200 {
        let session = state
            .inner
            .chat_sessions
            .lock()
            .await
            .get(id)
            .expect("session");
        if session.turns.len() == count && !session.turns.last().expect("turn").pending {
            return session;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the intake conversation never reached {count} settled turns");
}

#[tokio::test]
async fn a_follow_up_continues_the_same_conversation() {
    let state = test_support::state();
    let first = start_intake(
        &state,
        Box::new(StreamingIntake { fail: false }),
        intake_request("Add export"),
        "Add export",
    )
    .await
    .expect("first");
    wait_for_turns(&state, &first.conversation_id, 1).await;

    let mut follow_up = intake_request("Add export, board only");
    follow_up.conversation_id = Some(first.conversation_id.clone());
    let second = start_intake(
        &state,
        Box::new(StreamingIntake { fail: false }),
        follow_up,
        "Add export, board only",
    )
    .await
    .expect("follow-up");

    assert_eq!(second.conversation_id, first.conversation_id);
    let session = wait_for_turns(&state, &second.conversation_id, 2).await;
    assert_eq!(session.turns[1].prompt, "Add export, board only");
    assert_eq!(
        session.title, "Add export",
        "the title stays the first question"
    );
}

#[tokio::test]
async fn a_follow_up_to_an_unknown_conversation_is_not_found() {
    let state = test_support::state();
    let mut request = intake_request("Add export");
    request.conversation_id = Some("chat-missing".into());
    let error = start_intake(
        &state,
        Box::new(StreamingIntake { fail: false }),
        request,
        "Add export",
    )
    .await
    .expect_err("unknown conversation");
    assert_eq!(error.into_response().status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_follow_up_is_refused_while_the_previous_run_is_pending() {
    let state = test_support::state();
    let request = intake_request("Add export");
    state
        .inner
        .chat_sessions
        .lock()
        .await
        .start_run(
            "chat-pending-intake",
            agents::FLUID_ID,
            &request,
            "2026-11-27T10:00:00Z",
        )
        .expect("pending session");
    let mut follow_up = intake_request("And the board?");
    follow_up.conversation_id = Some("chat-pending-intake".into());
    let error = start_intake(
        &state,
        Box::new(StreamingIntake { fail: false }),
        follow_up,
        "And the board?",
    )
    .await
    .expect_err("pending run");
    assert_eq!(error.into_response().status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_follow_up_cannot_extend_another_conversation() {
    let state = test_support::state();
    let mut other = intake_request("Review the parser");
    other.task_key = "task-review".into();
    state
        .inner
        .chat_sessions
        .lock()
        .await
        .start_run(
            "chat-other-agent",
            agents::FLUID_ID,
            &other,
            "2026-11-27T10:00:00Z",
        )
        .expect("other session");
    let mut follow_up = intake_request("And the board?");
    follow_up.conversation_id = Some("chat-other-agent".into());
    let error = start_intake(
        &state,
        Box::new(StreamingIntake { fail: false }),
        follow_up,
        "And the board?",
    )
    .await
    .expect_err("not an intake");
    assert_eq!(error.into_response().status(), StatusCode::BAD_REQUEST);
}
