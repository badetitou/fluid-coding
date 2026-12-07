//! The Finding Ledger (ADR-0066): per-rule reviewer feedback, the not-useful rate, the probation
//! state, repeat-key dismissal, "blind first" and the per-rule cut of listed findings. No I/O, no
//! clock: time and the review state are inputs. The file store is `fluid_index::ledger`.

mod logic;
mod types;
mod view;

pub use logic::*;
pub use types::*;
pub use view::*;

#[cfg(test)]
mod tests;
