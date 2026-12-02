//! Plugin seams for the coding shell. The core owns contracts and registries; adapters live in
//! upper layers (`fluid-server`, `fluid-wasm`) and never leak into domain types.

pub mod agent;
pub mod edit;
pub mod forge;
pub mod language;
pub mod language_providers;
pub mod marketplace;
pub mod narrative;
pub mod registry;
pub mod review_tab;
pub mod trust;

pub use agent::*;
pub use edit::*;
pub use forge::*;
pub use language::*;
pub use language_providers::*;
pub use marketplace::*;
pub use narrative::*;
pub use registry::*;
pub use review_tab::*;
pub use trust::*;
