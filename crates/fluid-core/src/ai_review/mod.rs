//! The AI review (#319, ADR-0066): the first producer of `findings`. An agent reads the reviewed diff
//! and answers JSON; everything that decides what the reviewer sees is here, pure and tested, not in
//! the prompt: the closed rule taxonomy, the budget, what of the change is sent, tolerant parsing, and
//! grounding every finding in a line of the diff before it is listed. The agent run itself, the cache
//! and the routes are in `fluid-server`.

mod assemble;
mod cache_key;
mod error;
#[cfg(test)]
mod fixture_tests;
mod ground;
#[cfg(test)]
mod hardening_tests;
mod parse;
mod prompt;
mod secret;
mod select;
mod settings;
mod taxonomy;
#[cfg(test)]
mod test_support;

pub use assemble::{AssembleInput, MESSAGE_CHARS, SOURCE, assemble};
pub use cache_key::{VIEWED_NOTE, cache_key, diff_fingerprint, flag_viewed};
pub use error::AiReviewError;
pub use ground::{DiffIndex, clean_path};
pub use parse::{MAX_ANSWER_BYTES, Parsed, RawFinding, parse_answer};
pub use prompt::build_prompt;
pub use secret::is_secret_path;
pub use select::{Selection, render_file, select_diff};
pub use settings::*;
pub use taxonomy::{RULE_PREFIX, RULES, lookup_rule};

/// Version of the prompt and the answer contract. It is part of the cache key: a new version never
/// serves an answer computed by an older prompt.
pub const PROMPT_VERSION: &str = "1";

/// The id of the built-in AI review analysis.
pub const ANALYSIS_ID: &str = "ai-review";
