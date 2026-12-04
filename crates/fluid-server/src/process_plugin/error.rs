//! The typed failures of one process-plugin call, and the redaction every message passes through.

use std::fmt;

/// What the plugin line looked like when it was not a response to the call. Only the start of the
/// line is kept, after redaction.
const SNIPPET_CHARS: usize = 120;

/// Why a call to a process plugin failed. Each variant has a stable `code()`; the message never
/// holds a credential (see [`Redactor`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ProcessError {
    /// The program could not be started.
    Spawn { message: String },
    /// Too many plugin processes are running; this call waited and gave up.
    Busy { limit: usize },
    /// The plugin answered `initialize` with another protocol version, id or kind than expected.
    Handshake {
        field: &'static str,
        expected: String,
        got: String,
    },
    /// The call did not finish in time; the process was killed.
    Timeout { millis: u64 },
    /// The plugin wrote more than the cap; the process was killed.
    OutputTooLarge { limit: usize },
    /// A line that is not JSON, or a response to another request.
    Protocol { reason: String },
    /// The process ended before it answered.
    Crashed { status: String, stderr: String },
    /// The plugin answered with a JSON-RPC error.
    Rpc { code: i64, message: String },
    /// The plugin's answer does not have the shape the port expects.
    BadResult { message: String },
    /// Talking to the process failed.
    Io { message: String },
}

/// JSON-RPC's "method not found": the plugin does not offer the method.
pub(crate) const METHOD_NOT_FOUND: i64 = -32601;

impl ProcessError {
    pub(crate) fn code(&self) -> &'static str {
        match self {
            Self::Spawn { .. } => "process_spawn_failed",
            Self::Busy { .. } => "process_busy",
            Self::Handshake { .. } => "process_handshake_mismatch",
            Self::Timeout { .. } => "process_timeout",
            Self::OutputTooLarge { .. } => "process_output_too_large",
            Self::Protocol { .. } => "process_protocol_error",
            Self::Crashed { .. } => "process_crashed",
            Self::Rpc { .. } => "process_rpc_error",
            Self::BadResult { .. } => "process_bad_result",
            Self::Io { .. } => "process_io_error",
        }
    }

    pub(crate) fn is_method_not_found(&self) -> bool {
        matches!(self, Self::Rpc { code, .. } if *code == METHOD_NOT_FOUND)
    }

    pub(crate) fn protocol(redactor: &Redactor, reason: &str, line: &[u8]) -> Self {
        // Redact the whole line, then cut: a secret that straddles the cut must not leak as a prefix.
        let text = redactor.apply(&String::from_utf8_lossy(line));
        let snippet: String = text.trim().chars().take(SNIPPET_CHARS).collect();
        Self::Protocol {
            reason: format!("{reason}: `{snippet}`"),
        }
    }
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn { message } => write!(f, "cannot start the plugin process: {message}"),
            Self::Busy { limit } => write!(
                f,
                "{limit} plugin processes are already running; try again in a moment"
            ),
            Self::Handshake {
                field,
                expected,
                got,
            } => write!(
                f,
                "handshake refused: the plugin answered {field} `{got}`, expected `{expected}`"
            ),
            Self::Timeout { millis } => write!(f, "the plugin did not answer within {millis} ms"),
            Self::OutputTooLarge { limit } => {
                write!(f, "the plugin wrote more than {limit} bytes to stdout")
            }
            Self::Protocol { reason } => write!(f, "protocol error: {reason}"),
            Self::Crashed { status, stderr } if stderr.is_empty() => {
                write!(f, "the plugin process ended ({status}) before it answered")
            }
            Self::Crashed { status, stderr } => write!(
                f,
                "the plugin process ended ({status}) before it answered: {stderr}"
            ),
            Self::Rpc { code, message } => write!(f, "the plugin answered error {code}: {message}"),
            Self::BadResult { message } => write!(f, "unexpected plugin answer: {message}"),
            Self::Io { message } => write!(f, "cannot talk to the plugin process: {message}"),
        }
    }
}

impl std::error::Error for ProcessError {}

/// Replaces every secret of one call with `***`, in the raw and in the JSON-escaped form. Applied to
/// anything the plugin wrote that reaches a log or an error.
#[derive(Debug, Clone, Default)]
pub(crate) struct Redactor {
    needles: Vec<String>,
}

impl Redactor {
    pub(crate) fn new(secrets: &[String]) -> Self {
        let mut needles = Vec::new();
        for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
            needles.push(secret.clone());
            if let Ok(escaped) = serde_json::to_string(secret) {
                let inner = escaped.trim_matches('"').to_string();
                if inner != *secret {
                    needles.push(inner);
                }
            }
        }
        // Longest first, so a secret that contains another is replaced whole.
        needles.sort_by_key(|needle| std::cmp::Reverse(needle.len()));
        Self { needles }
    }

    pub(crate) fn apply(&self, text: &str) -> String {
        self.needles
            .iter()
            .fold(text.to_string(), |text, needle| text.replace(needle, "***"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redaction_covers_the_raw_and_the_escaped_secret() {
        let redactor = Redactor::new(&["tok\"en-1".into(), String::new()]);
        assert_eq!(redactor.apply("a tok\"en-1 b"), "a *** b");
        assert_eq!(redactor.apply(r#"{"t":"tok\"en-1"}"#), r#"{"t":"***"}"#);
        assert_eq!(Redactor::new(&[]).apply("plain"), "plain");
    }

    #[test]
    fn every_variant_has_its_own_code() {
        let codes = [
            ProcessError::Spawn {
                message: "x".into(),
            }
            .code(),
            ProcessError::Timeout { millis: 1 }.code(),
            ProcessError::Busy { limit: 1 }.code(),
            ProcessError::OutputTooLarge { limit: 1 }.code(),
            ProcessError::Protocol { reason: "x".into() }.code(),
            ProcessError::Crashed {
                status: "x".into(),
                stderr: String::new(),
            }
            .code(),
            ProcessError::Rpc {
                code: 1,
                message: "x".into(),
            }
            .code(),
            ProcessError::BadResult {
                message: "x".into(),
            }
            .code(),
            ProcessError::Io {
                message: "x".into(),
            }
            .code(),
            ProcessError::Handshake {
                field: "id",
                expected: "a".into(),
                got: "b".into(),
            }
            .code(),
        ];
        let mut unique = codes.to_vec();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), codes.len());
    }
}
