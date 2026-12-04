//! Plugin seams for the coding shell. The core owns contracts and registries; adapters live in
//! upper layers (`fluid-server`) and never leak into domain types.

pub mod agent;
pub mod edit;
pub mod forge;
pub mod marketplace;
pub mod registry;
pub mod review_tab;
pub mod tool_servers;
pub mod trust;

pub use agent::*;
pub use edit::*;
pub use forge::*;
pub use marketplace::*;
pub use registry::*;
pub use review_tab::*;
pub use tool_servers::*;
pub use trust::*;
