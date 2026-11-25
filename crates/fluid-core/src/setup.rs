//! Pure, I/O-free setup contracts and helpers (ADR-0015). The filesystem adapter lives in
//! `fluid-server`; this module only validates and merges data that has already been observed.

mod helpers;
mod types;

#[cfg(test)]
mod tests;

pub use helpers::*;
pub use types::*;
