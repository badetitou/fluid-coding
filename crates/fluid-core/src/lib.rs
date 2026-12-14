//! Pure domain core for fluid-coding.
//!
//! This crate must stay free of I/O, async runtimes and environment access so the same code can be
//! compiled for native use and for WebAssembly.

pub mod ai_review;
pub mod attachments;
pub mod branch_delete;
pub mod change;
pub mod change_tree;
pub mod checks;
pub mod cost;
pub mod diff;
pub mod inspect_view;
pub mod ledger;
pub mod model_view;
pub mod plugins;
pub mod projects;
pub mod review_state;
pub mod role;
pub mod run_activity;
pub mod run_state;
pub mod session_graph;
pub mod sessions;
pub mod setup;
pub mod structure_view;
pub mod tags;
pub mod tags_map;
pub mod tasks;
pub mod text;
pub mod verification;

pub use attachments::*;
pub use branch_delete::*;
pub use change::*;
pub use change_tree::*;
pub use checks::*;
pub use cost::*;
pub use diff::*;
pub use inspect_view::*;
pub use ledger::*;
pub use model_view::*;
pub use plugins::agent::*;
pub use plugins::analysis::*;
pub use plugins::edit::*;
pub use plugins::forge::*;
pub use plugins::marketplace::*;
pub use plugins::registry::*;
pub use plugins::review_tab::*;
pub use plugins::tool_servers::*;
pub use plugins::trust::*;
pub use plugins::view::*;
pub use plugins::workspace::*;
pub use projects::*;
pub use review_state::*;
pub use role::*;
pub use run_activity::*;
pub use run_state::*;
pub use session_graph::*;
pub use sessions::*;
pub use setup::*;
pub use structure_view::*;
pub use tags::*;
pub use tags_map::*;
pub use tasks::*;
pub use verification::*;

/// Version of the wire contract. Bump on breaking changes.
pub const CONTRACT_VERSION: u32 = 1;
