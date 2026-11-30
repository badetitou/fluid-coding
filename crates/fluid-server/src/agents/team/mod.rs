//! Team runs (ADR-0054): the Fluid Agent runs a team's lead as an ACP session and gives it one MCP
//! tool, `delegate`. Each call runs a member as a child ACP session of the same run.
//!
//! | File           | Responsibility                                                         |
//! |----------------|------------------------------------------------------------------------|
//! | `registry.rs`  | runs in flight: id, token, inherited scope, stop cascade, bridge spec  |
//! | `lead.rs`      | starts the lead with the roster and the bridge declared                |
//! | `delegate.rs`  | runs one member, one at a time, and returns its answer                 |
//! | `correlate.rs` | links a delegation to the lead's own `delegate` tool call              |
//! | `nested.rs`    | forwards a member's events to the lead's progress as `Nested`          |
//! | `providers.rs` | team member provider id to ACP command and model                       |

use std::sync::Arc;

mod correlate;
mod delegate;
mod lead;
mod nested;
mod providers;
mod registry;

#[cfg(test)]
mod real_tests;
#[cfg(test)]
mod scripted_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use correlate::delegate_args;
pub(crate) use delegate::{DelegateError, delegate};
pub(crate) use lead::run_lead;
pub(crate) use registry::{BridgeSpec, TeamRun, lookup, stop_children};
#[cfg(test)]
pub(crate) use registry::{NewTeamRun, RunGuard, credentials_for, register};

/// The lead's handle on its team run, carried in `AcpConfig`: the adapter declares the bridge from it
/// and reports the lead's tool calls to it.
#[derive(Clone)]
pub(crate) struct LeadLink(pub(crate) Arc<TeamRun>);

impl std::fmt::Debug for LeadLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LeadLink({})", self.0.id)
    }
}

impl PartialEq for LeadLink {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for LeadLink {}
