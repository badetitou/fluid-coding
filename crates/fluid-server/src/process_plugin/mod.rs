//! The process runtime for Analysis and Forge plugins (ADR-0064 R4g, docs/contracts/process-plugins.md).
//!
//! | File             | Responsibility                                                      |
//! | ---------------- | ------------------------------------------------------------------- |
//! | `spec.rs`        | manifest `config` to a spawnable command, contained in its directory |
//! | `client.rs`      | the one JSON-RPC stdio client: handshake, limits, redaction         |
//! | `running.rs`     | one spawned process: stderr drain, kill of its group on every end   |
//! | `error.rs`       | typed failures and the `Redactor`                                   |
//! | `analysis.rs`    | `ProcessAnalysis` over `AnalysisPort`                               |
//! | `export.rs`      | the Model snapshot and change set a plugin is handed                |
//! | `forge.rs`       | `ProcessForge`: manifest, capabilities, the credentialed call       |
//! | `forge_port.rs`  | its `ForgePort` impl, one `forge/<operation>` per method            |
//! | `forge_wire.rs`  | the wire edges of the types that carry no serde                     |

mod analysis;
mod client;
mod error;
mod export;
mod forge;
mod forge_port;
mod forge_wire;
mod running;
mod spec;
#[cfg(test)]
mod tests;

use serde_json::Value;

pub(crate) use analysis::ProcessAnalysis;
pub(crate) use forge::ProcessForge;
pub(crate) use spec::ProcessSpec;

use error::ProcessError;

/// One call from synchronous code (the registry build asks a new plugin for its results). It runs
/// on its own thread with its own runtime, so it is safe inside or outside the server's runtime.
pub(crate) fn call_blocking(
    spec: &ProcessSpec,
    method: &str,
    params: Value,
    secrets: &[String],
) -> Result<Value, ProcessError> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| ProcessError::Io {
                        message: error.to_string(),
                    })?;
                runtime.block_on(client::call(spec, method, params, secrets))
            })
            .join()
            .unwrap_or_else(|_| {
                Err(ProcessError::Io {
                    message: "the call thread stopped".into(),
                })
            })
    })
}
