//! Plugin marketplace: a plain-file catalog lists review-tab plugins; the server fetches it, installs
//! a verified manifest into `.fluid/plugins/<id>/`, and records enable/disable in `.fluid/plugins.json`.
//! Parsing, checksums, settings and the merged view are pure and live here; the I/O is in
//! `fluid-index` and `fluid-server`.

mod catalog;
mod checksum;
mod error;
mod settings;
#[cfg(test)]
mod tests;
mod view;

pub use catalog::*;
pub use checksum::*;
pub use error::*;
pub use settings::*;
pub use view::*;
