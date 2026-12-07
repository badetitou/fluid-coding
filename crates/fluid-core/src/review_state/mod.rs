//! Review progress state (ADR-0065): marks per file tied to a content hash, derived statuses,
//! batch operations and roll-ups. No I/O and no clock: hashes and time are inputs.

mod input;
mod logic;
mod types;

pub use input::*;
pub use logic::*;
pub use types::*;

#[cfg(test)]
mod tests;
