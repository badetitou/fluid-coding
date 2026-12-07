//! Finding verification (ADR-0066, issue #296): the wire types of `POST /api/review/verify`, the
//! budget, the request plan and the rule that turns evidence into a state. No I/O, no clock, no
//! process: the server writes the test through the Agent port and runs the project's test command;
//! this module only decides what the outcome proves.

mod logic;
mod types;

pub use logic::*;
pub use types::*;

#[cfg(test)]
mod tests;
