//! The process runtime for Analysis and Forge plugins (ADR-0064 R4g, docs/contracts/process-plugins.md).
//!
//! | File             | Responsibility                                                      |
//! | ---------------- | ------------------------------------------------------------------- |
//! | `spec.rs`        | manifest `config` to a spawnable command, contained in its directory |
//! | `message.rs`     | the JSON-RPC message layer, shared with the WASM runtime (R4h)       |
//! | `client.rs`      | the one JSON-RPC stdio client: handshake, limits, redaction         |
//! | `running.rs`     | one spawned process: stderr drain, kill of its group on every end   |
//! | `error.rs`       | typed failures and the `Redactor`                                   |
//! | `analysis.rs`    | `ProcessAnalysis` over `AnalysisPort`                               |
//! | `export.rs`      | the Model snapshot and change set a plugin is handed                |
//! | `forge.rs`       | `ProcessForge`: manifest, capabilities, the credentialed call       |
//! | `forge_port.rs`  | its `ForgePort` impl, one `forge/<operation>` per method            |
//! | `forge_wire.rs`  | the wire edges of the types that carry no serde                     |
//! | `inspect.rs`     | `analysis/inspect` (entity sections), shared with the WASM runtime  |

mod analysis;
mod client;
pub(crate) mod error;
pub(crate) mod export;
mod forge;
mod forge_port;
mod forge_wire;
pub(crate) mod inspect;
pub(crate) mod message;
mod running;
mod spec;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use analysis::ProcessAnalysis;
pub(crate) use forge::ProcessForge;
pub(crate) use spec::ProcessSpec;
