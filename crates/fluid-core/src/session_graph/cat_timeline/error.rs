//! Why a trace has no CAT dataset. Typed, never a panic and never a silent drop.

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CatError {
    /// No span, or no session that holds one: there is nothing to draw.
    #[error("no spans captured")]
    NoSpans,
    /// No call span has a real time (ADR-0046, ADR-0085 point 3: a duration is never invented).
    #[error("no tool call has a recorded time")]
    NoTiming,
    /// A time or a duration is beyond what CAT's data allows.
    #[error("out of CAT's range: {detail}")]
    OutOfRange { detail: String },
}

impl CatError {
    /// The code a route answers with.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoSpans => "no_spans",
            Self::NoTiming => "no_timing",
            Self::OutOfRange { .. } => "out_of_range",
        }
    }

    pub(super) fn range(detail: impl Into<String>) -> Self {
        Self::OutOfRange {
            detail: detail.into(),
        }
    }
}
