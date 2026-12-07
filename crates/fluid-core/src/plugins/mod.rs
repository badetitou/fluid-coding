//! Plugin seams for the coding shell. The core owns contracts and registries; adapters live in
//! upper layers (`fluid-server`) and never leak into domain types.

pub mod agent;
pub mod analysis;
pub mod change_shape;
mod change_shape_parts;
#[cfg(test)]
mod change_shape_tests;
pub mod edit;
pub mod forge;
pub mod marketplace;
pub mod registry;
pub mod result_shapes;
#[cfg(test)]
mod result_shapes_tests;
pub mod review_tab;
pub mod tool_servers;
pub mod trust;
pub mod view;
#[cfg(test)]
mod view_tests;
pub mod workspace;

pub use agent::*;
pub use analysis::*;
pub use change_shape::*;
pub use edit::*;
pub use forge::*;
pub use marketplace::*;
pub use registry::*;
pub use result_shapes::*;
pub use review_tab::*;
pub use tool_servers::*;
pub use trust::*;
pub use view::*;
pub use workspace::*;
