//! The typed failures of one call into a WASM plugin. Message-level failures (handshake, protocol,
//! rpc, bad result) are the process contract's own `ProcessError`, so both transports report the same
//! codes for the same fault; the rest are about the sandbox.

use std::fmt;

use crate::process_plugin::error::ProcessError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WasmError {
    /// The module could not be loaded: unreadable, over the size cap, does not compile, or imports
    /// something it may not. It is never bound, so this only explains why.
    Module { reason: String },
    /// The call used more than its instruction budget.
    Fuel { budget: u64 },
    /// The module asked for more memory than the cap.
    Memory { limit: usize },
    /// The call ran past its wall-clock deadline.
    Timeout { millis: u64 },
    /// The request is bigger than the plugin may be handed.
    Input { limit: usize },
    /// The answer is bigger than the plugin may write.
    Output { limit: usize, got: usize },
    /// The module trapped (unreachable, out of bounds, divide by zero, ...).
    Trap { message: String },
    /// The module does not follow the ABI: a missing or mistyped export, a pointer outside its memory.
    Abi { reason: String },
    /// Too many WASM calls run at once; this one waited and gave up.
    Busy { limit: usize },
    /// The message exchange failed (see `ProcessError`).
    Message(ProcessError),
}

impl WasmError {
    pub(crate) fn code(&self) -> &'static str {
        match self {
            Self::Module { .. } => "wasm_module",
            Self::Fuel { .. } => "wasm_fuel",
            Self::Memory { .. } => "wasm_memory",
            Self::Timeout { .. } => "wasm_timeout",
            Self::Input { .. } => "wasm_input",
            Self::Output { .. } => "wasm_output",
            Self::Trap { .. } => "wasm_trap",
            Self::Abi { .. } => "wasm_abi",
            Self::Busy { .. } => "wasm_busy",
            Self::Message(error) => error.code(),
        }
    }

    pub(crate) fn abi(reason: impl Into<String>) -> Self {
        Self::Abi {
            reason: reason.into(),
        }
    }
}

impl From<ProcessError> for WasmError {
    fn from(error: ProcessError) -> Self {
        Self::Message(error)
    }
}

impl fmt::Display for WasmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Module { reason } => write!(f, "the WASM module was refused: {reason}"),
            Self::Fuel { budget } => {
                write!(f, "the plugin used more than its {budget} instructions")
            }
            Self::Memory { limit } => {
                write!(f, "the plugin needs more than {limit} bytes of memory")
            }
            Self::Timeout { millis } => write!(f, "the plugin did not answer within {millis} ms"),
            Self::Input { limit } => {
                write!(
                    f,
                    "the request is larger than the {limit} bytes the plugin accepts"
                )
            }
            Self::Output { limit, got } => {
                write!(
                    f,
                    "the plugin answered {got} bytes, more than the {limit} allowed"
                )
            }
            Self::Trap { message } => write!(f, "the plugin trapped: {message}"),
            Self::Abi { reason } => write!(f, "the plugin breaks the WASM ABI: {reason}"),
            Self::Busy { limit } => write!(
                f,
                "{limit} WASM plugin calls are already running; try again in a moment"
            ),
            Self::Message(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for WasmError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sandbox_fault_has_its_own_code() {
        let codes = [
            WasmError::Module { reason: "x".into() }.code(),
            WasmError::Fuel { budget: 1 }.code(),
            WasmError::Memory { limit: 1 }.code(),
            WasmError::Timeout { millis: 1 }.code(),
            WasmError::Input { limit: 1 }.code(),
            WasmError::Output { limit: 1, got: 2 }.code(),
            WasmError::Trap {
                message: "x".into(),
            }
            .code(),
            WasmError::abi("x").code(),
            WasmError::Busy { limit: 1 }.code(),
        ];
        let mut unique = codes.to_vec();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), codes.len());
        let handshake = ProcessError::Protocol { reason: "x".into() };
        assert_eq!(WasmError::from(handshake).code(), "process_protocol_error");
    }
}
