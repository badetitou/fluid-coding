//! Pure domain core for fluid-coding.
//!
//! This crate must stay free of I/O, async runtimes and environment access so the same code can be
//! compiled for native use and for WebAssembly.

pub mod change;
pub mod impact;
pub mod language;
pub mod matrix;
pub mod model;
pub mod plugins;
pub mod projects;
pub mod setup;
pub mod tags;
pub mod tasks;

pub use change::*;
pub use impact::*;
pub use language::*;
pub use matrix::*;
pub use model::*;
pub use plugins::LanguagePlugin;
pub use plugins::agent::*;
pub use plugins::edit::*;
pub use plugins::forge::*;
pub use plugins::language_providers::*;
pub use plugins::narrative::*;
pub use plugins::registry::*;
pub use projects::*;
pub use setup::*;
pub use tags::*;
pub use tasks::*;

/// Version of the wire contract. Bump on breaking changes.
pub const CONTRACT_VERSION: u32 = 1;
