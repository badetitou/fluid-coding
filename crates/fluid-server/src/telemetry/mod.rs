//! Loopback-only OTLP/HTTP JSON receiver. It never forwards a batch: spans are normalized and
//! appended to the active project's local trace store.
//!
//! # Adapters and the GenAI mapping (ADR-0085 point 7)
//!
//! Each adapter documents its mapping table: `claude.rs` (Claude Code), `normalize.rs` and
//! `opencode.rs` (opencode). Attribute names shared by all providers are read in `otlp`.
//!
//! Codex has no adapter and no table: it exports no GenAI spans in this repo today, so nothing is
//! mapped. A Codex run is still recorded through the run span fluid writes for every background run
//! (`agents/run_span.rs`, provider `codex`) and through its transcript spans.

mod claude;
mod env;
mod normalize;
mod opencode;
mod otlp;

#[cfg(test)]
mod capture_tests;
#[cfg(test)]
mod claude_tests;
#[cfg(test)]
mod env_tests;
#[cfg(test)]
mod genai_tests;
#[cfg(test)]
mod opencode_tests;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use axum::{body::Bytes, extract::State, http::StatusCode};

use crate::{AppState, error::ApiError, session_traces::safe_id, settings};

pub(crate) use claude::adapt_claude;
pub(crate) use env::{CONVERSATION_ATTRIBUTE, RunTelemetry, endpoint_port, traceparent};
pub(crate) use normalize::{is_opencode, normalize};
pub(crate) use opencode::nest_opencode_subagents;
pub(crate) use otlp::{parse, spans};

pub(crate) const MAX_OTLP_BYTES: usize = 2 * 1024 * 1024;

pub(crate) async fn ingest(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<StatusCode, ApiError> {
    if body.len() > MAX_OTLP_BYTES {
        return Err(ApiError::payload_too_large(format!(
            "OTLP batch is {} bytes (limit {MAX_OTLP_BYTES})",
            body.len()
        )));
    }
    let request = parse(&body)
        .map_err(|error| ApiError::bad_request(format!("invalid OTLP JSON: {error}")))?;
    let config = settings::read(&state.inner.settings_path);
    let spans: Vec<_> = spans(&request, &config.capture_content)
        .into_iter()
        .filter_map(normalize)
        .collect();
    let mut grouped: BTreeMap<String, Vec<fluid_core::session_graph::TraceSpan>> = BTreeMap::new();
    for span in spans {
        let conversation = span
            .conversation_id
            .as_deref()
            .map(safe_id)
            .filter(|id| !id.is_empty())
            .or_else(|| Some(safe_id(&span.trace_id)))
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| "unknown".into());
        grouped.entry(conversation).or_default().push(span);
    }
    let store = state.inner.traces.lock().await;
    for (conversation, batch) in grouped {
        store.append(&conversation, &batch)?;
    }
    Ok(StatusCode::NO_CONTENT)
}
