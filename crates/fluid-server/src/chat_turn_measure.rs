//! Measures of a settled chat turn: the tokens the run used and when it started and ended (#369).
//! They are written once the run settles, next to the turn `record` or `fail` just stored.

use fluid_core::TokenUsage;

use crate::chat_sessions::{ChatSessionError, ChatSessionStore};

impl ChatSessionStore {
    /// Stamps the last turn, once settled, with its usage and run times. `usage` stays absent when the
    /// agent reported none: a missing measure is never stored as zero. A turn still pending, or a
    /// conversation that is gone, is left as it is.
    pub(crate) fn set_turn_measure(
        &self,
        id: &str,
        usage: Option<TokenUsage>,
        started_at: &str,
        ended_at: &str,
    ) -> Result<(), ChatSessionError> {
        let path = self.path(id)?;
        if !path.exists() {
            return Ok(());
        }
        let mut session = self.read_path(&path)?;
        if let Some(turn) = session.turns.last_mut().filter(|turn| !turn.pending) {
            turn.usage = usage;
            turn.started_at = Some(started_at.to_string());
            turn.ended_at = Some(ended_at.to_string());
            self.write(&session)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "chat_turn_measure_tests.rs"]
mod tests;
