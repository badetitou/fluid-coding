//! The runs that wait on someone: a question the user answers, and a stop that cancels the turn.
//! Same scripted agent and helpers as `run_tests`.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use fluid_core::{AgentEvent, AnswerValue, QuestionAnswer, TrustMode};

use super::run_tests::{Recorder, config, python_available, request, scratch, worktree};
use super::*;
use crate::agents::runs::stop_run;

#[tokio::test]
async fn a_question_is_shown_and_its_answer_goes_back_to_the_agent() {
    if !python_available() {
        return;
    }
    let dir = scratch("question");
    let progress = Arc::new(Recorder::default());
    let answerer = {
        let progress = progress.clone();
        tokio::spawn(async move {
            loop {
                let asked = progress.events().into_iter().find_map(|event| match event {
                    AgentEvent::Question { question, tool } => Some((question, tool)),
                    _ => None,
                });
                if let Some((question, tool)) = asked {
                    assert_eq!(tool, "ask-1");
                    let answer = QuestionAnswer {
                        question_id: question.id,
                        answer: BTreeMap::from([(
                            "color".to_string(),
                            AnswerValue::One("blue".into()),
                        )]),
                    };
                    assert!(
                        answer_question("acp-run-question", answer),
                        "the run is waiting"
                    );
                    return;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
    };
    let run = run(
        request(TrustMode::Auto, Some("acp-run-question")),
        config("question", &[], worktree(&dir)),
        Some(progress.clone()),
    );
    let response = tokio::time::timeout(Duration::from_secs(30), run)
        .await
        .expect("the run ends")
        .expect("the run answers");
    answerer.await.expect("answered");
    assert_eq!(response.messages, ["action=accept color=blue"]);
}

#[tokio::test]
async fn stopping_asks_the_agent_to_cancel_and_the_run_is_stopped_by_the_user() {
    if !python_available() {
        return;
    }
    let dir = scratch("cancel");
    let marker = dir.join("cancelled.marker");
    let progress = Arc::new(Recorder::default());
    let stopper = {
        let progress = progress.clone();
        tokio::spawn(async move {
            while !progress
                .events()
                .iter()
                .any(|event| matches!(event, AgentEvent::ToolStarted(_)))
            {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            assert!(stop_run("acp-run-cancel"));
        })
    };
    let marker_arg = marker.to_str().expect("utf8").to_string();
    let run = run(
        request(TrustMode::Auto, Some("acp-run-cancel")),
        config("cancel", &[marker_arg.as_str()], worktree(&dir)),
        Some(progress.clone()),
    );
    let error = tokio::time::timeout(Duration::from_secs(30), run)
        .await
        .expect("the run ends")
        .expect_err("a stopped run fails");
    stopper.await.expect("stopped");
    assert_eq!(error.message, STOPPED_BY_USER);
    assert!(
        marker.exists(),
        "the agent received session/cancel before the kill"
    );
    assert!(
        !stop_run("acp-run-cancel"),
        "a finished run is no longer registered"
    );
}
