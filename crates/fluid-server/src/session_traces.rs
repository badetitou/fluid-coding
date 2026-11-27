//! Append-only JSONL trace store under `<active project>/.fluid-coding/traces/`.
//!
//! Only spans normalized from the loopback OTLP receiver reach this store. Files are keyed by a
//! sanitized conversation id, written via a temp sibling + rename, and never placed in the chat
//! session directory.

use std::{
    fmt, fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use fluid_core::session_graph::TraceSpan;

/// Hard cap per conversation file: an old trace can never make a read unbounded.
pub(crate) const MAX_SPANS_PER_CONVERSATION: usize = 20_000;
/// Byte cap per conversation file, enforced on read and on write: writes drop the oldest spans to
/// stay under it, so a file the store wrote can always be read back.
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug)]
pub(crate) enum SessionTraceError {
    InvalidId,
    Io(String),
    Json(String),
    TooLarge(String),
}

impl fmt::Display for SessionTraceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId => write!(formatter, "invalid conversation id"),
            Self::Io(message) => write!(formatter, "trace storage error: {message}"),
            Self::Json(message) => write!(formatter, "invalid trace file: {message}"),
            Self::TooLarge(message) => write!(formatter, "trace read rejected: {message}"),
        }
    }
}

#[derive(Debug)]
pub(crate) struct SessionTraceStore {
    root: PathBuf,
}

impl SessionTraceStore {
    pub(crate) fn new(workspace_root: &Path) -> Self {
        Self {
            root: workspace_root.join(".fluid-coding/traces"),
        }
    }

    pub(crate) fn path(&self, id: &str) -> Result<PathBuf, SessionTraceError> {
        if !is_valid_id(id) {
            return Err(SessionTraceError::InvalidId);
        }
        Ok(self.root.join(format!("{id}.jsonl")))
    }

    /// Appends one OTLP batch to the conversation file, keeping the newest spans when capped.
    pub(crate) fn append(
        &self,
        conversation_id: &str,
        spans: &[TraceSpan],
    ) -> Result<(), SessionTraceError> {
        if spans.is_empty() {
            return Ok(());
        }
        let path = self.path(conversation_id)?;
        let mut stored = self.read_path(&path)?;
        stored.extend(spans.iter().cloned());
        if stored.len() > MAX_SPANS_PER_CONVERSATION {
            let skip = stored.len() - MAX_SPANS_PER_CONVERSATION;
            stored.drain(..skip);
        }
        self.write(&path, &stored)
    }

    /// One pass over every trace file: callers correlate the returned spans in memory, so a
    /// multi-session analysis never performs N requests or N file reads per session.
    pub(crate) fn load_all(&self) -> Result<Vec<TraceSpan>, SessionTraceError> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        let mut paths = Vec::new();
        for entry in fs::read_dir(&self.root).map_err(io_error)? {
            let path = entry.map_err(io_error)?.path();
            if path.extension().and_then(|value| value.to_str()) == Some("jsonl") {
                paths.push(path);
            }
        }
        paths.sort();
        let mut spans = Vec::new();
        for path in paths {
            spans.extend(self.read_path(&path)?);
        }
        spans.sort_by(|left, right| {
            left.start_ms
                .cmp(&right.start_ms)
                .then_with(|| left.span_id.cmp(&right.span_id))
        });
        Ok(spans)
    }

    fn read_path(&self, path: &Path) -> Result<Vec<TraceSpan>, SessionTraceError> {
        let metadata = match fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(io_error(error)),
        };
        if metadata.len() > MAX_FILE_BYTES {
            return Err(SessionTraceError::TooLarge(format!(
                "{} is {} bytes",
                path.file_name().unwrap_or_default().to_string_lossy(),
                metadata.len()
            )));
        }
        let text = fs::read_to_string(path).map_err(io_error)?;
        text.lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                serde_json::from_str::<TraceSpan>(line)
                    .map_err(|error| SessionTraceError::Json(error.to_string()))
            })
            .collect()
    }

    fn write(&self, path: &Path, spans: &[TraceSpan]) -> Result<(), SessionTraceError> {
        fs::create_dir_all(&self.root).map_err(io_error)?;
        let encoded = encode_newest(spans, MAX_FILE_BYTES)?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp = self.root.join(format!(
            ".{}.{}.{nanos}.tmp",
            path.file_name().unwrap_or_default().to_string_lossy(),
            std::process::id()
        ));
        fs::write(&temp, encoded).map_err(io_error)?;
        fs::rename(&temp, path).map_err(|error| {
            let _ = fs::remove_file(&temp);
            io_error(error)
        })
    }
}

/// Encodes JSONL lines for the newest spans that fit in `budget` bytes, keeping file order.
pub(crate) fn encode_newest(spans: &[TraceSpan], budget: u64) -> Result<String, SessionTraceError> {
    let mut lines = Vec::new();
    let mut used = 0u64;
    for span in spans.iter().rev() {
        let mut line = serde_json::to_string(span)
            .map_err(|error| SessionTraceError::Json(error.to_string()))?;
        line.push('\n');
        let size = line.len() as u64;
        if used + size > budget {
            break;
        }
        used += size;
        lines.push(line);
    }
    lines.reverse();
    Ok(lines.concat())
}

/// Opaque ids match the chat-session rules: no separators, no traversal, bounded length.
pub(crate) fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// Maps external telemetry ids onto safe file names without rejecting a run over a punctuation mark.
pub(crate) fn safe_id(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(80)
        .collect()
}

fn io_error(error: std::io::Error) -> SessionTraceError {
    SessionTraceError::Io(error.to_string())
}
