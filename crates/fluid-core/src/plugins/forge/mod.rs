//! Typed forge seam: connected GitHub/GitLab accounts and read-only review access.
//!
//! This module owns contracts and pure mappings only. HTTP, token storage and UI live in upper
//! layers; nothing here performs I/O, reads the environment or touches the filesystem.

mod brief;
mod manifests;
mod ops;
mod port;
mod stack;
mod types;
mod wire;

#[cfg(test)]
mod tests;

pub use brief::to_change_brief;
pub use manifests::*;
pub use ops::*;
pub use port::*;
pub use stack::*;
pub use types::*;
pub use wire::*;
