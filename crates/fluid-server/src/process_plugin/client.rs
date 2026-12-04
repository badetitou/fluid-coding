//! The one JSON-RPC 2.0 stdio client every process plugin goes through (docs/contracts/process-plugins.md).
//!
//! A call spawns the plugin, checks its `initialize` answer, sends the one request (credentials
//! only now, in its params), reads the one response and kills the process group. The whole call is
//! bounded by a timeout; stdout is bounded by a size cap; stderr is drained to tracing, truncated.
//! Every string a plugin wrote that reaches a log or an error goes through the call's `Redactor`.

use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, ChildStdout},
    sync::Semaphore,
    time::{Duration, timeout},
};

use super::{
    error::{ProcessError, Redactor},
    running::Running,
    spec::ProcessSpec,
};

/// The contract version both sides must name in the handshake.
pub(crate) const PROTOCOL_VERSION: u64 = 1;

const HANDSHAKE_ID: u64 = 1;
const CALL_ID: u64 = 2;
const STDERR_LOG_CHARS: usize = 1000;
const STDERR_ERROR_CHARS: usize = 400;

/// A failure inside the exchange: the process closed its pipe (the cause is its exit and stderr), or
/// something typed.
enum Fault {
    Closed,
    Failed(ProcessError),
}

impl From<ProcessError> for Fault {
    fn from(error: ProcessError) -> Self {
        Self::Failed(error)
    }
}

/// Calls `method` on the plugin and returns its `result`. `secrets` are the values of `params`
/// that must never appear in a log or an error.
pub(crate) async fn call(
    spec: &ProcessSpec,
    method: &str,
    params: Value,
    secrets: &[String],
) -> Result<Value, ProcessError> {
    call_limited(&SPAWNS, SPAWN_WAIT, spec, method, params, secrets).await
}

/// Plugin processes running at once, across every plugin and every call.
pub(crate) const MAX_PROCESSES: usize = 8;
/// How long a call waits for a free slot before it answers `process_busy`.
const SPAWN_WAIT: Duration = Duration::from_secs(5);
static SPAWNS: Semaphore = Semaphore::const_new(MAX_PROCESSES);

/// Like `call`, with the slots to take one from and how long to wait for it.
pub(super) async fn call_limited(
    slots: &Semaphore,
    wait: Duration,
    spec: &ProcessSpec,
    method: &str,
    params: Value,
    secrets: &[String],
) -> Result<Value, ProcessError> {
    let redactor = Redactor::new(secrets);
    // The permit is held until the process is gone: it is dropped when this function returns.
    let _slot = match timeout(wait, slots.acquire()).await {
        Ok(Ok(permit)) => permit,
        _ => {
            return Err(ProcessError::Busy {
                limit: MAX_PROCESSES,
            });
        }
    };
    let (running, stdin, stdout) = Running::spawn(spec)?;
    let outcome = timeout(
        spec.timeout,
        exchange(spec, stdin, stdout, method, params, &redactor),
    )
    .await;
    let (status, stderr) = running.finish().await;
    let stderr = redactor.apply(String::from_utf8_lossy(&stderr).trim());
    let result = match outcome {
        Err(_) => Err(ProcessError::Timeout {
            millis: u64::try_from(spec.timeout.as_millis()).unwrap_or(u64::MAX),
        }),
        Ok(Ok(value)) => Ok(value),
        Ok(Err(Fault::Failed(error))) => Err(error),
        Ok(Err(Fault::Closed)) => Err(ProcessError::Crashed {
            status: status.map_or_else(|| "no exit status".into(), |status| status.to_string()),
            stderr: tail(&stderr, STDERR_ERROR_CHARS),
        }),
    };
    log_outcome(spec, method, &stderr, result.as_ref().err());
    result
}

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
                runtime.block_on(call(spec, method, params, secrets))
            })
            .join()
            .unwrap_or_else(|_| {
                Err(ProcessError::Io {
                    message: "the call thread stopped".into(),
                })
            })
    })
}

fn log_outcome(spec: &ProcessSpec, method: &str, stderr: &str, error: Option<&ProcessError>) {
    let stderr = tail(stderr, STDERR_LOG_CHARS);
    match error {
        Some(error) => tracing::warn!(
            plugin = %spec.id, method, code = error.code(), %stderr,
            "process plugin call failed"
        ),
        None if !stderr.is_empty() => {
            tracing::debug!(plugin = %spec.id, method, %stderr, "process plugin stderr")
        }
        None => {}
    }
}

/// The last `chars` characters of `text`.
fn tail(text: &str, chars: usize) -> String {
    let count = text.chars().count();
    text.chars().skip(count.saturating_sub(chars)).collect()
}

async fn exchange(
    spec: &ProcessSpec,
    mut stdin: ChildStdin,
    stdout: ChildStdout,
    method: &str,
    params: Value,
    redactor: &Redactor,
) -> Result<Value, Fault> {
    let mut out = BufReader::new(stdout);
    let mut budget = spec.max_output;
    write_line(&mut stdin, request(HANDSHAKE_ID, "initialize", hello(spec))).await?;
    let reply = read_response(&mut out, HANDSHAKE_ID, &mut budget, spec, redactor).await?;
    check_handshake(spec, &reply)?;
    // The plugin is who the manifest says: only now do the call's params (and its credentials) go out.
    write_line(&mut stdin, request(CALL_ID, method, params)).await?;
    drop(stdin);
    read_response(&mut out, CALL_ID, &mut budget, spec, redactor).await
}

pub(super) fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

/// The params of `initialize`: who the kernel believes it is talking to.
pub(super) fn hello(spec: &ProcessSpec) -> Value {
    json!({ "protocolVersion": PROTOCOL_VERSION, "id": spec.id, "kind": spec.kind })
}

async fn write_line(stdin: &mut ChildStdin, message: Value) -> Result<(), Fault> {
    let mut line = message.to_string();
    line.push('\n');
    let sent = async {
        stdin.write_all(line.as_bytes()).await?;
        stdin.flush().await
    };
    sent.await.map_err(|error| match error.kind() {
        std::io::ErrorKind::BrokenPipe => Fault::Closed,
        _ => Fault::Failed(ProcessError::Io {
            message: error.to_string(),
        }),
    })
}

fn check_handshake(spec: &ProcessSpec, reply: &Value) -> Result<(), ProcessError> {
    let got = |field: &str| match reply.get(field) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => "(missing)".into(),
    };
    let version = PROTOCOL_VERSION.to_string();
    let fields: [(&'static str, &str); 3] = [
        ("protocolVersion", version.as_str()),
        ("id", spec.id.as_str()),
        ("kind", spec.kind),
    ];
    for (field, expected) in fields {
        let got = got(field);
        if got != expected {
            return Err(ProcessError::Handshake {
                field,
                expected: expected.to_string(),
                got: got.chars().take(80).collect(),
            });
        }
    }
    Ok(())
}

/// Reads lines until the response to request `id`. A line that is not JSON, or answers another
/// request, is a protocol error; so is going over the byte budget (the cap on stdout).
async fn read_response(
    out: &mut BufReader<ChildStdout>,
    id: u64,
    budget: &mut usize,
    spec: &ProcessSpec,
    redactor: &Redactor,
) -> Result<Value, Fault> {
    loop {
        let mut line = Vec::new();
        let mut limited = (&mut *out).take(*budget as u64 + 1);
        let read = limited
            .read_until(b'\n', &mut line)
            .await
            .map_err(|error| ProcessError::Io {
                message: error.to_string(),
            })?;
        if read == 0 {
            return Err(Fault::Closed);
        }
        if read > *budget {
            return Err(ProcessError::OutputTooLarge {
                limit: spec.max_output,
            }
            .into());
        }
        *budget -= read;
        if line.trim_ascii().is_empty() {
            continue;
        }
        let protocol = |reason: &str| ProcessError::protocol(redactor, reason, &line);
        let message: Value =
            serde_json::from_slice(&line).map_err(|_| protocol("not a JSON line"))?;
        if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Err(protocol("not a JSON-RPC 2.0 message").into());
        }
        if message.get("id").and_then(Value::as_u64) != Some(id) {
            return Err(protocol(&format!("not the response to request {id}")).into());
        }
        if let Some(error) = message.get("error") {
            let code = error.get("code").and_then(Value::as_i64).unwrap_or(0);
            let text = error.get("message").and_then(Value::as_str).unwrap_or("");
            return Err(ProcessError::Rpc {
                code,
                message: tail(&redactor.apply(text), STDERR_ERROR_CHARS),
            }
            .into());
        }
        return message
            .get("result")
            .cloned()
            .ok_or_else(|| protocol("neither `result` nor `error`").into());
    }
}
