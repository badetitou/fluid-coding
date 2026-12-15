use std::{future::Future, pin::Pin, sync::Arc, time::Duration};

use axum::{extract::Path, extract::State, http::StatusCode, response::IntoResponse};
use fluid_core::{
    AgentEvent, AgentPort, AgentProgress, AgentResponse, AgentTranscript, PluginError,
    PluginManifest, ToolActivity, ToolStatus, TrustMode,
};
use serde_json::json;

use super::*;
use crate::routes::test_support;

const DRAFT_JSON: &str = r#"{"reply":"Draft ready.","draft":{"title":"Add export","body":"Context","subtasks":["Add button"]}}"#;
const QUESTION_JSON: &str = r#"{"reply":"Which screen?","questions":[{"id":"q1","items":[{"key":"screen","header":"Screen","question":"Where should export live?","multiple":false,"custom":false,"options":[{"value":"board","label":"Board"},{"value":"home","label":"Now"}]}]}],"draft":null,"set":null}"#;

fn user(content: &str) -> IntakeMessage {
    IntakeMessage {
        role: IntakeRole::User,
        content: content.into(),
    }
}

/// Emits text and a running tool before answering, so the test can observe the pending turn.
pub(super) struct StreamingIntake {
    pub(super) fail: bool,
}

impl StreamingIntake {
    fn answer() -> AgentResponse {
        AgentResponse {
            // Self-reported name: the settled session must keep the plugin id, not this.
            agent: "implementer".into(),
            session: String::new(),
            patches: Vec::new(),
            messages: vec![DRAFT_JSON.into()],
            narrative: None,
        }
    }
}

impl AgentPort for StreamingIntake {
    fn manifest(&self) -> PluginManifest {
        let mut manifest = crate::agents::FakeAgent.manifest();
        manifest.id = "intake-probe".into();
        manifest
    }

    fn run<'a>(
        &'a self,
        _request: &'a AgentRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        Box::pin(async move {
            if self.fail {
                return Err(PluginError::new("intake-probe", "boom"));
            }
            Ok(Self::answer())
        })
    }

    fn run_with_progress<'a>(
        &'a self,
        request: &'a AgentRequest,
        progress: Arc<dyn AgentProgress>,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        Box::pin(async move {
            if self.fail {
                return Err(PluginError::new("intake-probe", "boom"));
            }
            progress.emit(AgentEvent::Text("Reading the brief".into()));
            progress.emit(AgentEvent::ToolStarted(ToolActivity {
                id: "read-1".into(),
                name: "read".into(),
                summary: "STATUS.md".into(),
                status: ToolStatus::Running,
                output: None,
                run: Some(AgentTranscript::default()),
                position: 1,
                question: None,
                at: None,
                ended_at: None,
            }));
            tokio::time::sleep(Duration::from_millis(90)).await;
            progress.emit(AgentEvent::ToolFinished {
                id: "read-1".into(),
                status: ToolStatus::Done,
                output: Some("done".into()),
            });
            self.run(request).await
        })
    }
}

/// A provider-agnostic script: ask a question, then propose a draft once the user's answer is in the
/// prompt. It stands in for the same contract reply from fluid, Claude Code or Codex.
struct QuestionThenDraft;

impl AgentPort for QuestionThenDraft {
    fn manifest(&self) -> PluginManifest {
        let mut manifest = crate::agents::FakeAgent.manifest();
        manifest.id = "intake-question-probe".into();
        manifest
    }

    fn run<'a>(
        &'a self,
        request: &'a AgentRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>> {
        Box::pin(async move {
            let answer = request.prompt.contains("Screen: Board");
            Ok(AgentResponse {
                agent: "intake-question-probe".into(),
                session: String::new(),
                patches: Vec::new(),
                messages: vec![if answer { DRAFT_JSON } else { QUESTION_JSON }.into()],
                narrative: None,
            })
        })
    }
}

async fn wait_for_settled(state: &crate::AppState, id: &str) -> fluid_core::ChatSession {
    for _ in 0..200 {
        let session = state
            .inner
            .chat_sessions
            .lock()
            .await
            .get(id)
            .expect("session");
        if !session.turns.last().expect("turn").pending {
            return session;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the intake run never settled");
}

pub(super) fn intake_request(prompt: &str) -> AgentRequest {
    AgentRequest {
        model: None,
        attachments: Vec::new(),
        conversation_id: None,
        task_key: "task-intake".into(),
        prompt: prompt.into(),
        trust: TrustMode::Task,
        files: Vec::new(),
        brief: None,
    }
}

#[tokio::test]
async fn a_background_run_shows_progress_then_settles_with_a_draft() {
    let state = test_support::state();
    let before = state.inner.workspace.read().await.tasks.read().await.len();
    let prompt = build_prompt(&[user("Add CSV export")], &[]);
    let started = start_intake(
        &state,
        Arc::new(StreamingIntake { fail: false }),
        intake_request(&prompt),
        "Add CSV export",
    )
    .await
    .expect("start");
    assert!(started.conversation_id.starts_with("chat-"));
    assert_eq!(started.agent, "intake-probe");

    let mut saw_progress = false;
    for _ in 0..100 {
        let session = state
            .inner
            .chat_sessions
            .lock()
            .await
            .get(&started.conversation_id)
            .expect("session");
        let turn = &session.turns[0];
        if turn.pending
            && turn.messages.join(" ").contains("Reading the brief")
            && turn
                .tools
                .first()
                .is_some_and(|tool| tool.status == ToolStatus::Running)
        {
            saw_progress = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(
        saw_progress,
        "the pending turn never showed text and a running tool"
    );

    let session = wait_for_settled(&state, &started.conversation_id).await;
    assert_eq!(session.title, "Add CSV export");
    assert_eq!(session.task_key, "task-intake");
    assert_eq!(session.agent, "intake-probe");
    assert_eq!(session.trust, TrustMode::Task);
    assert!(!session.turns[0].pending);
    assert_eq!(session.turns[0].tools.len(), 1);
    assert!(session.turns[0].messages.join(" ").contains(DRAFT_JSON));

    let reply = result(State(state.clone()), Path(started.conversation_id))
        .await
        .expect("result")
        .0;
    assert_eq!(reply.reply, "Draft ready.");
    let draft = reply.draft.expect("draft");
    assert_eq!(draft.title, "Add export");
    assert_eq!(draft.subtasks, vec!["Add button"]);
    assert_eq!(
        state.inner.workspace.read().await.tasks.read().await.len(),
        before
    );
    assert!(state.inner.patches.read().await.is_empty());
}

#[tokio::test]
async fn a_failed_run_settles_as_an_error_and_has_no_draft() {
    let state = test_support::state();
    let started = start_intake(
        &state,
        Arc::new(StreamingIntake { fail: true }),
        intake_request("Add export"),
        "Add export",
    )
    .await
    .expect("start");
    let session = wait_for_settled(&state, &started.conversation_id).await;
    assert_eq!(
        session.turns[0].messages,
        vec!["The run failed: intake-probe: boom".to_string()]
    );
    let error = result(State(state.clone()), Path(started.conversation_id))
        .await
        .expect_err("a failed run has no result");
    let response = error.into_response();
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    assert!(state.inner.patches.read().await.is_empty());
}

#[tokio::test]
async fn an_unfinished_run_has_no_result_yet() {
    let state = test_support::state();
    let started = start_intake(
        &state,
        Arc::new(StreamingIntake { fail: false }),
        intake_request("Add export"),
        "Add export",
    )
    .await
    .expect("start");
    let error = result(State(state), Path(started.conversation_id))
        .await
        .expect_err("pending run");
    assert_eq!(error.into_response().status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_question_answer_reaches_the_follow_up_in_the_same_conversation() {
    let state = test_support::state();
    let started = start_intake(
        &state,
        Arc::new(QuestionThenDraft),
        intake_request("Add export"),
        "Add export",
    )
    .await
    .expect("first run");

    let _ = wait_for_settled(&state, &started.conversation_id).await;
    let first = result(State(state.clone()), Path(started.conversation_id.clone()))
        .await
        .expect("question reply")
        .0;
    let question = first.questions.expect("questions");
    assert_eq!(question[0].items[0].key, "screen");
    assert!(first.draft.is_none() && first.set.is_none());

    // This is the user turn the web card formats and sends through the same intake route.
    let answer = "Answers:\nScreen: Board";
    let follow_prompt = build_prompt(
        &[
            user("Add export"),
            IntakeMessage {
                role: IntakeRole::Assistant,
                content: first.reply,
            },
            user(answer),
        ],
        &[],
    );
    let mut follow_up = intake_request(&follow_prompt);
    follow_up.conversation_id = Some(started.conversation_id.clone());
    let next = start_intake(&state, Arc::new(QuestionThenDraft), follow_up, answer)
        .await
        .expect("follow-up run");
    assert_eq!(next.conversation_id, started.conversation_id);

    let session = wait_for_settled(&state, &started.conversation_id).await;
    assert_eq!(
        session.turns.len(),
        2,
        "the answer must not start a new conversation"
    );
    assert!(
        session.turns[1].prompt.contains(answer),
        "the follow-up prompt must carry the answer"
    );
    let final_reply = result(State(state), Path(started.conversation_id))
        .await
        .expect("draft reply")
        .0;
    assert_eq!(final_reply.reply, "Draft ready.");
    assert!(final_reply.questions.is_none());
    assert_eq!(final_reply.draft.expect("draft").title, "Add export");
}

#[test]
fn the_start_wire_shape_stays_camel_case() {
    let start = IntakeStart {
        conversation_id: "chat-1".into(),
        agent: "fluid".into(),
    };
    assert_eq!(
        serde_json::to_value(start).expect("json"),
        json!({ "conversationId": "chat-1", "agent": "fluid" })
    );
}

#[tokio::test]
async fn the_turn_shows_the_users_words_not_the_transcript_prompt() {
    let state = test_support::state();
    let prompt = build_prompt(&[user("Add CSV export")], &[]);
    let started = start_intake(
        &state,
        Arc::new(StreamingIntake { fail: false }),
        intake_request(&prompt),
        "Add CSV export",
    )
    .await
    .expect("start");

    let running = state
        .inner
        .chat_sessions
        .lock()
        .await
        .get(&started.conversation_id)
        .expect("session");
    assert_eq!(running.turns[0].prompt, "Add CSV export");

    let settled = wait_for_settled(&state, &started.conversation_id).await;
    assert_eq!(settled.turns[0].prompt, "Add CSV export");
    assert!(!settled.turns[0].prompt.contains("Conversation so far"));
}
