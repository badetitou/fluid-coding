//! Review-tab plugins: the review page renders its tabs from this catalog, never from a hard-coded
//! list. Built-in tabs implement [`ReviewTab`]; project plugins are manifests read from
//! `.fluid/plugins/<dir>/plugin.json` by an upper layer and merged here, purely.

mod builtin;
mod catalog;
mod manifest;
#[cfg(test)]
mod tests;

pub use builtin::*;
pub use catalog::*;
pub use manifest::*;

/// One review tab. An implementation describes itself; the data it shows comes from the route its
/// kind already uses (for Structure, `/api/model/analysis`), so the port stays pure.
pub trait ReviewTab: Send + Sync {
    fn manifest(&self) -> ReviewTabManifest;
}
