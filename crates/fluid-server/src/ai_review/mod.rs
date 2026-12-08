//! The first findings source (#319, ADR-0066 "AI review"): an on-demand analysis that asks the
//! project's default agent, through the Agent port, to review the reviewed diff, then keeps only what
//! checks out (`fluid_core::ai_review`). Nothing here runs by itself: the reviewer clicks "Run AI
//! review". The agent is asked at `task` trust with its cwd in the checkout, so it gets no write access
//! and no command; no worktree is created and nothing is written.

mod cache;
mod inputs;
mod plugin;
#[cfg(test)]
mod route_tests;
mod run;
#[cfg(test)]
mod run_tests;
mod service;
#[cfg(test)]
mod test_agent;

pub(crate) use plugin::{AiReviewPlugin, ai_review_manifest};
pub(crate) use service::AiReviewService;
