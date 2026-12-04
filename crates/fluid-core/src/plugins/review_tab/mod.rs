//! The pre-port review-tab manifest shape (ADR-0059), kept for what still reads it: manifests
//! installed before the ports existed and the marketplace's validation of downloaded plugins. The
//! review bar itself is the View port (`plugins/view.rs`): its tabs come from the registry.

mod manifest;
#[cfg(test)]
mod tests;

pub use manifest::*;
