//! The run against the real opencode CLI, by hand only.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use fluid_core::{AgentEvent, AnswerValue, QuestionAnswer, TrustMode};

use super::questions::answer_question;
use super::tests::{Collect, config, request};
use super::*;
use crate::agents::cli::Workdir;

/// The real CLI end to end: starts `opencode serve`, runs a shell call, and reads the answer back.
/// Needs the opencode CLI and a configured model, so it is run by hand:
/// `cargo test -p fluid-server real_opencode -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "needs the opencode CLI and a configured model"]
async fn real_opencode_run_streams_a_shell_call() {
    let dir = std::env::temp_dir().join(format!("fluid-live-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch directory");
    let config = CliConfig {
        cwd: Some(Workdir::TaskWorktree(dir.clone())),
        command: "opencode run --format json".into(),
        ..config()
    };
    let mut request = request(TrustMode::Auto);
    request.prompt =
        "Run the shell command `echo live-ok` with your bash tool, then answer done.".into();
    let progress = Arc::new(Collect::default());
    let response = run(request, config, Some(progress.clone()))
        .await
        .expect("the run finishes");
    let events = progress.0.lock().expect("lock");
    assert!(
        events.iter().any(|event| matches!(
            event,
            AgentEvent::ToolStarted(tool) if tool.name == "shell"
        )),
        "{events:?}"
    );
    // The answer's wording varies from run to run; the shell output it reports is what must hold.
    assert!(
        events.iter().any(|event| matches!(
            event,
            AgentEvent::ToolFinished { output: Some(output), .. } if output.contains("live-ok")
        )),
        "{events:?}"
    );
    assert!(!response.messages.is_empty(), "{response:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real CLI asks the user a question; the test answers it while the run waits, and the answer
/// reaches the agent. Run by hand: `cargo test -p fluid-server real_opencode_question -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "needs the opencode CLI and a configured model"]
async fn real_opencode_question_takes_the_answer_from_the_dock() {
    let conversation = format!("live-question-{}", std::process::id());
    let mut request = request(TrustMode::Propose);
    request.conversation_id = Some(conversation.clone());
    request.prompt = "Use the question tool exactly once to ask me which color I prefer, with the options red and blue. Wait for my reply, then answer with only the color I chose.".into();
    let progress = Arc::new(Collect::default());
    let answerer = {
        let progress = progress.clone();
        tokio::spawn(async move {
            loop {
                let asked = progress
                    .0
                    .lock()
                    .expect("lock")
                    .iter()
                    .find_map(|event| match event {
                        AgentEvent::Question { question, .. } => Some(question.clone()),
                        _ => None,
                    });
                if let Some(question) = asked {
                    let answer = QuestionAnswer {
                        question_id: question.id.clone(),
                        answer: BTreeMap::from([(
                            question.items[0].key.clone(),
                            AnswerValue::One("blue".into()),
                        )]),
                    };
                    assert!(answer_question(&conversation, answer), "the run is waiting");
                    return;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        })
    };
    // No model flag: the run uses the model opencode is configured with, as the dock does.
    let config = CliConfig {
        command: "opencode run --format json".into(),
        ..config()
    };
    let response = run(request, config, Some(progress.clone()))
        .await
        .expect("the run finishes");
    answerer.await.expect("the answer was sent");
    let events = progress.0.lock().expect("lock");
    assert!(
        events.iter().any(|event| matches!(
            event,
            AgentEvent::ToolStarted(tool) if tool.name == "question"
        )),
        "{events:?}"
    );
    assert!(
        response.messages.join(" ").to_lowercase().contains("blue"),
        "{response:?}"
    );
}
