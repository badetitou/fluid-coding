//! Pure trace → graph transform for agent session analysis.
//!
//! No I/O, clock or async here: the server collects spans and passes a `SessionTrace` in, this module
//! returns a deterministic, size-bounded graph. All vectors and maps are ordered, so the same input
//! always serializes to the same JSON.

mod assemble;
mod batch;
mod cost;
mod edges;
mod groups;
mod layout;
mod mcp;
mod model;
mod place;
mod resolve;
mod transcript;
mod transcript_timing;

#[cfg(test)]
mod assemble_tests;
#[cfg(test)]
mod cost_tests;
#[cfg(test)]
mod genai_tests;
#[cfg(test)]
mod mcp_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod transcript_tests;

pub use assemble::assemble_spans;
pub use layout::build_session_graph;
pub use model::*;
pub use transcript::{TRANSCRIPT_SOURCE, transcript_spans};
pub use transcript_timing::{TIMING_ATTRIBUTE, parse_rfc3339_ms};
