//! Tags (ADR-0070): project-level concepts and tags, resolved over the Model's entities. Pure: the
//! caller passes entity facts and the stored definitions; nothing here reads a file or a clock.

mod error;
mod facts;
mod pattern;
mod provided;
mod report;
mod resolve;
mod rules;
mod types;
mod validate;
mod wire;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_provided;
#[cfg(test)]
mod tests_support;
#[cfg(test)]
mod tests_wire;

pub use error::*;
pub use facts::*;
pub use provided::*;
pub use report::*;
pub use resolve::*;
pub use rules::{RulePreview, preview_rule};
pub use types::*;
pub use validate::*;
pub use wire::*;
