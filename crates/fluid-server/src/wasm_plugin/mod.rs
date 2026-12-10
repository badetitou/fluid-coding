//! The WASM runtime for Analysis plugins (ADR-0064 R4h, docs/contracts/wasm-plugins.md): wasmtime runs
//! a core module with no imports but an optional `log`, on the same JSON-RPC messages as the process
//! runtime, under fuel, memory, deadline and size limits.
//!
//! | File          | Responsibility                                                          |
//! | ------------- | ----------------------------------------------------------------------- |
//! | `spec.rs`     | manifest `entry` and `config` to a module path and its `WasmLimits`     |
//! | `module.rs`   | shared engine and epoch ticker; load, compile, import check, `WasmModule` |
//! | `call.rs`     | one call: fresh `Store`, limits, ABI, typed failure classification      |
//! | `analysis.rs` | `WasmAnalysis` over `AnalysisPort`, snapshot inline                     |
//! | `inspect.rs`  | `analysis/inspect` (entity sections) over the same bounded call         |
//! | `error.rs`    | `WasmError` and its stable `wasm_*` codes                               |

mod analysis;
mod call;
pub(crate) mod error;
mod inspect;
mod module;
mod spec;
#[cfg(test)]
mod tests;

pub(crate) use analysis::WasmAnalysis;
pub(crate) use spec::WasmSpec;
