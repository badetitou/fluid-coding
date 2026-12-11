//! One batched route for the lazy analysis canvas. All selected sessions are resolved and their
//! spans are read in a single pass before the pure core builds the graph.

use std::collections::BTreeSet;

use axum::{
    Json,
    extract::{Query, State},
};
use fluid_core::session_graph::{GraphOptions, LayoutDirection, SessionGraph, build_session_graph};
use serde::Deserialize;

use crate::{AppState, error::ApiError, session_traces::is_valid_id};

// An open batch shows its calls: a run's batches routinely hold dozens, and every row it leaves
// out is counted as dropped. The canvas only renders what is on screen.
const DEFAULT_MAX_NODES: usize = 1_000;
const DEFAULT_MAX_CALLS: usize = 200;
const MAX_NODES: usize = 2_000;
const MAX_CALLS: usize = 500;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnalysisQuery {
    #[serde(default)]
    ids: String,
    /// A parent task key: analyse the sessions of its child tasks as one graph.
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    expand: String,
    #[serde(default = "default_max_nodes")]
    max_nodes: usize,
    #[serde(default = "default_max_calls")]
    max_calls_per_batch: usize,
    #[serde(default)]
    direction: LayoutDirection,
}

fn default_max_nodes() -> usize {
    DEFAULT_MAX_NODES
}

fn default_max_calls() -> usize {
    DEFAULT_MAX_CALLS
}

pub(crate) async fn analyze(
    State(state): State<AppState>,
    Query(query): Query<AnalysisQuery>,
) -> Result<Json<SessionGraph>, ApiError> {
    let parent = match query.parent.as_deref().filter(|key| !key.is_empty()) {
        Some(key) => Some(super::session_parent::resolve_parent(&state, key).await?),
        None => None,
    };
    let ids = match &parent {
        Some(parent) => parent.session_ids.clone(),
        None => parse_ids(&query.ids, 20, "ids")?,
    };
    let expand = parse_ids(&query.expand, 200, "expand")?;
    let options = GraphOptions {
        max_nodes: bounded(query.max_nodes, MAX_NODES, "maxNodes")?,
        max_calls_per_batch: bounded(query.max_calls_per_batch, MAX_CALLS, "maxCallsPerBatch")?,
        expanded: expand,
        direction: query.direction,
    };

    let trace = super::session_trace::resolve_trace(&state, ids).await?;
    let mut graph = build_session_graph(&trace, &options);
    if let Some(parent) = parent {
        fluid_core::session_graph::group_under_parent(&mut graph, &parent.key, &parent.title);
    }
    Ok(Json(graph))
}

pub(super) fn parse_ids(value: &str, max: usize, name: &str) -> Result<Vec<String>, ApiError> {
    let mut ids = BTreeSet::new();
    for raw in value.split(',') {
        let id = raw.trim();
        if id.is_empty() {
            continue;
        }
        if !is_valid_id(id) {
            return Err(ApiError::bad_request(format!("invalid {name} id `{id}`")));
        }
        if !ids.insert(id.to_string()) {
            continue;
        }
        if ids.len() > max {
            return Err(ApiError::bad_request(format!(
                "too many {name} ids (max {max})"
            )));
        }
    }
    if name == "ids" && ids.is_empty() {
        return Err(ApiError::bad_request("ids is required"));
    }
    Ok(ids.into_iter().collect())
}

fn bounded(value: usize, max: usize, name: &str) -> Result<usize, ApiError> {
    if value == 0 || value > max {
        return Err(ApiError::bad_request(format!("{name} must be 1..={max}")));
    }
    Ok(value)
}
