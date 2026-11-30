//! What the request handlers of one ACP run share: the access level, the progress sink, the message
//! text and tool-call mapper, the question inbox and the cancel signal.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError, atomic::AtomicU64},
};

use agent_client_protocol::v1::schema::StopReason;
use fluid_core::{AgentEvent, AgentProgress};
use tokio::sync::{Mutex as AsyncMutex, watch};

use super::{questions, update};
use crate::agents::{access::Access, team::LeadLink};

/// Everything the request handlers need, cloned into each of them.
#[derive(Clone)]
pub(super) struct Shared {
    pub(super) access: Access,
    pub(super) root: PathBuf,
    pub(super) progress: Option<Arc<dyn AgentProgress>>,
    /// The agent's message text so far; the final answer is parsed from it.
    pub(super) text: Arc<Mutex<String>>,
    pub(super) mapper: Arc<Mutex<update::Mapper>>,
    pub(super) inbox: Arc<AsyncMutex<questions::Inbox>>,
    pub(super) cancelled: watch::Receiver<bool>,
    pub(super) next_question: Arc<AtomicU64>,
    /// The team run this session leads, when it does (ADR-0054).
    pub(super) lead: Option<LeadLink>,
}

impl Shared {
    pub(super) fn new(
        access: Access,
        root: PathBuf,
        progress: Option<Arc<dyn AgentProgress>>,
        inbox: questions::Inbox,
        cancelled: watch::Receiver<bool>,
    ) -> Self {
        Self {
            access,
            root,
            progress,
            text: Arc::default(),
            mapper: Arc::default(),
            inbox: Arc::new(AsyncMutex::new(inbox)),
            cancelled,
            next_question: Arc::default(),
            lead: None,
        }
    }

    pub(super) fn with_lead(mut self, lead: Option<LeadLink>) -> Self {
        self.lead = lead;
        self
    }

    /// Tells the team run which calls the lead started, so a delegation can find its call.
    pub(super) fn report_started(&self, started: Vec<(String, serde_json::Value)>) {
        if let Some(lead) = &self.lead {
            for (id, input) in started {
                lead.0.observe_call(&id, &input);
            }
        }
    }

    pub(super) fn emit(&self, event: AgentEvent) {
        if let AgentEvent::Text(text) = &event {
            self.text
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push_str(text);
        }
        if let Some(progress) = &self.progress {
            progress.emit(event);
        }
    }

    pub(super) fn is_cancelled(&self) -> bool {
        *self.cancelled.borrow()
    }

    pub(super) fn answer_text(&self) -> String {
        self.text
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// What the turn produced besides its text.
pub(super) struct Turn {
    pub(super) stop: StopReason,
}
