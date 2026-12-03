//! Pure domain core for fluid-coding.
//!
//! This crate must stay free of I/O, async runtimes and environment access so the same code can be
//! compiled for native use and for WebAssembly.

pub mod attachments;
pub mod back_to_now;
pub mod branch_delete;
pub mod change;
pub mod change_tree;
pub mod checks;
pub mod diff;
pub mod graph_view;
pub mod impact;
pub mod language;
pub mod matrix;
pub mod miller;
pub mod model;
pub mod plugins;
pub mod projects;
pub mod role;
pub mod run_state;
pub mod session_graph;
pub mod sessions;
pub mod setup;
pub mod structure_matrix;
pub mod tags;
pub mod tasks;
pub mod team_run;
pub mod teams;
pub mod tools;

pub use attachments::*;
pub use back_to_now::*;
pub use branch_delete::*;
pub use change::*;
pub use change_tree::*;
pub use checks::*;
pub use diff::*;
pub use graph_view::*;
pub use impact::*;
pub use language::*;
pub use matrix::*;
pub use miller::*;
pub use model::*;
pub use plugins::LanguagePlugin;
pub use plugins::agent::*;
pub use plugins::edit::*;
pub use plugins::forge::*;
pub use plugins::language_providers::*;
pub use plugins::marketplace::*;
pub use plugins::narrative::*;
pub use plugins::registry::*;
pub use plugins::review_tab::*;
pub use plugins::trust::*;
pub use projects::*;
pub use role::*;
pub use run_state::*;
pub use session_graph::*;
pub use sessions::*;
pub use setup::*;
pub use structure_matrix::*;
pub use tags::*;
pub use tasks::*;
pub use team_run::*;
pub use teams::*;
pub use tools::*;

/// Version of the wire contract. Bump on breaking changes.
pub const CONTRACT_VERSION: u32 = 1;
