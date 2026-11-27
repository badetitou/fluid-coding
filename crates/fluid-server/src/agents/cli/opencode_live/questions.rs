//! Answers the dock sends to a run that waits on a question (ADR-0044). A run opens an inbox under
//! its conversation id while it lives; an answer for a run that is gone is refused, so the dock can
//! say the question is no longer open.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

use fluid_core::QuestionAnswer;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

static WAITING: LazyLock<Mutex<HashMap<String, UnboundedSender<QuestionAnswer>>>> =
    LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, HashMap<String, UnboundedSender<QuestionAnswer>>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The answers a run receives. Dropping it closes the conversation to answers.
pub(super) struct AnswerInbox {
    key: Option<String>,
    sender: UnboundedSender<QuestionAnswer>,
    receiver: UnboundedReceiver<QuestionAnswer>,
}

impl AnswerInbox {
    /// Opens the inbox for `conversation_id`. A run without one gets an inbox no answer can reach.
    pub(super) fn open(conversation_id: Option<&str>) -> Self {
        let (sender, receiver) = unbounded_channel();
        let key = conversation_id.map(str::to_string);
        if let Some(key) = &key {
            waiting().insert(key.clone(), sender.clone());
        }
        Self {
            key,
            sender,
            receiver,
        }
    }

    /// The next answer; `None` once no answer can arrive any more.
    pub(super) async fn next(&mut self) -> Option<QuestionAnswer> {
        self.receiver.recv().await
    }
}

impl Drop for AnswerInbox {
    fn drop(&mut self) {
        let Some(key) = &self.key else { return };
        let mut waiting = waiting();
        if waiting
            .get(key)
            .is_some_and(|sender| sender.same_channel(&self.sender))
        {
            waiting.remove(key);
        }
    }
}

/// Delivers an answer to the run in flight for `conversation_id`. Returns false when no run is
/// waiting for answers under that id.
pub(crate) fn answer_question(conversation_id: &str, answer: QuestionAnswer) -> bool {
    let sender = waiting().get(conversation_id).cloned();
    sender.is_some_and(|sender| sender.send(answer).is_ok())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use fluid_core::AnswerValue;

    use super::*;

    fn answer(question: &str) -> QuestionAnswer {
        QuestionAnswer {
            question_id: question.into(),
            answer: BTreeMap::from([("q0".to_string(), AnswerValue::One("red".into()))]),
        }
    }

    #[tokio::test]
    async fn an_answer_reaches_the_run_waiting_under_its_conversation() {
        let mut inbox = AnswerInbox::open(Some("chat-answer-test-open"));
        assert!(answer_question("chat-answer-test-open", answer("frm_1")));
        assert_eq!(inbox.next().await, Some(answer("frm_1")));
    }

    #[test]
    fn an_answer_for_a_run_that_is_gone_is_refused() {
        let inbox = AnswerInbox::open(Some("chat-answer-test-gone"));
        drop(inbox);
        assert!(!answer_question("chat-answer-test-gone", answer("frm_1")));
        assert!(!answer_question("", answer("frm_1")));
    }

    #[test]
    fn a_run_without_a_conversation_cannot_be_answered() {
        let _inbox = AnswerInbox::open(None);
        assert!(!answer_question("", answer("frm_1")));
    }
}
