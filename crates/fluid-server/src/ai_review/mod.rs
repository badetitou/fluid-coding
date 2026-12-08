//! The first findings source (#319, ADR-0066 "AI review"): an on-demand analysis that asks the
//! project's default agent, through the Agent port, to review the reviewed diff, then keeps only what
//! checks out (`fluid_core::ai_review`). Nothing here runs by itself: the reviewer clicks "Run AI
//! review". The agent runs in an empty scratch directory, not in the checkout (`scratch.rs`), at `task`
//! trust with an allowlisted environment, and is refused unless it can be gated; the server creates no
//! worktree, writes no project file and runs no command. `run.rs` says what that does and does not enforce.

mod cache;
#[cfg(test)]
mod confinement_tests;
mod idle;
mod inputs;
mod plugin;
#[cfg(test)]
mod route_tests;
mod run;
#[cfg(test)]
mod run_tests;
mod scratch;
mod service;
#[cfg(test)]
mod switch_tests;
#[cfg(test)]
mod test_agent;
#[cfg(test)]
mod wiring_tests;

pub(crate) use plugin::{AiReviewPlugin, ai_review_manifest};
pub(crate) use service::AiReviewService;
