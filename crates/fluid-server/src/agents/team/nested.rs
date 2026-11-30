//! A member's progress, forwarded to the lead's sink as `AgentEvent::Nested { parent }`.

use std::sync::{Arc, Mutex, PoisonError};

use fluid_core::{AgentEvent, AgentProgress, TokenUsage};

pub(super) struct NestedProgress {
    parent: String,
    sink: Arc<dyn AgentProgress>,
    usage: Mutex<Option<TokenUsage>>,
}

impl NestedProgress {
    pub(super) fn new(parent: String, sink: Arc<dyn AgentProgress>) -> Self {
        Self {
            parent,
            sink,
            usage: Mutex::new(None),
        }
    }

    /// The token usage the member reported, for its run span.
    pub(super) fn usage(&self) -> Option<TokenUsage> {
        self.usage
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl AgentProgress for NestedProgress {
    fn emit(&self, event: AgentEvent) {
        if let AgentEvent::Usage(usage) = &event {
            *self.usage.lock().unwrap_or_else(PoisonError::into_inner) = Some(usage.clone());
        }
        self.sink.emit(AgentEvent::Nested {
            parent: self.parent.clone(),
            event: Box::new(event),
        });
    }
}
