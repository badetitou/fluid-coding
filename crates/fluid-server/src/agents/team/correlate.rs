//! Links a delegation to the lead's own `delegate` tool call (ADR-0054 decision 4).
//!
//! The ACP adapter reports every call the lead starts, with its raw input. A call whose input is
//! `{ member, task }` is kept here. When the bridge forwards the same `{ member, task }`, the
//! delegation claims the oldest unclaimed call with that input and nests under its id. The call and
//! the HTTP request race, so a claim waits briefly before it gives up.

use std::{sync::PoisonError, time::Duration};

use fluid_core::{AgentEvent, ToolActivity, ToolStatus};
use serde_json::Value;

use super::registry::TeamRun;

const POLL: Duration = Duration::from_millis(25);

/// A `delegate`-shaped call the lead started.
pub(crate) struct Observed {
    id: String,
    member: String,
    task: String,
    claimed: bool,
}

fn text<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(Value::as_str).map(str::trim)
}

impl TeamRun {
    /// Called by the ACP adapter for each call the lead starts, with the call's raw input.
    pub(crate) fn observe_call(&self, id: &str, input: &Value) {
        let (Some(member), Some(task)) = (text(input, "member"), text(input, "task")) else {
            return;
        };
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Observed {
                id: id.to_string(),
                member: member.to_string(),
                task: task.to_string(),
                claimed: false,
            });
    }

    fn try_claim(&self, member: &str, task: &str) -> Option<String> {
        let mut calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        let call = calls
            .iter_mut()
            .find(|call| !call.claimed && call.member == member && call.task == task)?;
        call.claimed = true;
        Some(call.id.clone())
    }

    /// The id of the lead's tool call for this delegation, once the lead has reported it.
    pub(super) async fn claim_parent(&self, member: &str, task: &str) -> Option<String> {
        let (member, task) = (member.trim(), task.trim());
        let mut waited = Duration::ZERO;
        loop {
            if let Some(id) = self.try_claim(member, task) {
                return Some(id);
            }
            if waited >= self.claim_wait {
                return None;
            }
            tokio::time::sleep(POLL).await;
            waited += POLL;
        }
    }

    /// A parent for a delegation no tool call could be matched to: `delegate:<n>`, announced to the
    /// lead's progress so the member's events still have a place (nothing is dropped).
    pub(super) fn synthetic_parent(&self, member: &str, task: &str) -> String {
        let number = self
            .synthetic
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        let id = format!("delegate:{number}");
        if let Some(progress) = &self.progress {
            progress.emit(AgentEvent::ToolStarted(ToolActivity {
                id: id.clone(),
                name: fluid_core::DELEGATE_TOOL.into(),
                summary: ToolActivity::preview(&format!("{member}: {task}")),
                status: ToolStatus::Running,
                output: None,
                run: None,
                position: 0,
                question: None,
            }));
        }
        id
    }
}
