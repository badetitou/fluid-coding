//! Pure, I/O-free setup contracts and helpers (ADR-0015). The filesystem adapter lives in
//! `fluid-server`; this module only validates and merges data that has already been observed.

mod chat;
mod error;
mod helpers;
mod permission;
mod types;

#[cfg(test)]
mod tests;

pub use chat::*;
pub use error::*;
pub use helpers::*;
pub use permission::*;
pub use types::*;
