//! One batched route for the lazy analysis canvas. All selected sessions are resolved and their
//! spans are read in a single pass before the pure core builds the graph.

use std::collections::BTreeSet;

use axum::{
    Json,
    extract::{Query, State},
};
use fluid_core::session_graph::{
    GraphOptions, LayoutDirection, SessionGraph, SessionTrace, TraceSession, TraceSpan,
    assemble_spans, build_session_graph, transcript_spans,
};
use serde::Deserialize;

use crate::{
    AppState,
    chat_sessions::{ChatSessionError, ChatSessionStore},
    error::ApiError,
    session_traces::{is_valid_id, safe_id},
};

// An open batch shows its calls: a run's batches routinely hold dozens, and every row it leaves
// out is counted as dropped. The canvas only renders what is on screen.
const DEFAULT_MAX_NODES: usize = 1_000;
const DEFAULT_MAX_CALLS: usize = 200;
const MAX_NODES: usize = 2_000;
const MAX_CALLS: usize = 500;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnalysisQuery {
    ids: String,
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
    let ids = parse_ids(&query.ids, 20, "ids")?;
    let expand = parse_ids(&query.expand, 200, "expand")?;
    let options = GraphOptions {
        max_nodes: bounded(query.max_nodes, MAX_NODES, "maxNodes")?,
        max_calls_per_batch: bounded(query.max_calls_per_batch, MAX_CALLS, "maxCallsPerBatch")?,
        expanded: expand,
        direction: query.direction,
    };

    // Older traces were stored before provider spans were adapted, so they are adapted on read too.
    let spans: Vec<TraceSpan> = state
        .inner
        .traces
        .lock()
        .await
        .load_all()?
        .into_iter()
        .filter_map(crate::telemetry::normalize)
        .collect();
    let chat_store = state.inner.chat_sessions.lock().await;
    let agent_sessions = state.inner.sessions.read().await;
    // While a task worktree is under review, the canvas shows only the runs that produced it. Other
    // conversations stay available as soon as the user switches back to the main checkout.
    let scope = match crate::review::reviewed_task_key(&state).await {
        Some(task_key) => Some(review_scope(&chat_store, &task_key)?),
        None => None,
    };
    let mut sessions = Vec::with_capacity(ids.len());
    let mut selected = Vec::new();
    let mut seen_spans = BTreeSet::new();

    for id in ids {
        if scope.as_ref().is_some_and(|scope| !scope.allows(&id)) {
            continue;
        }
        let mut agent_ids = Vec::new();
        // Most agents export no telemetry; their stored transcript still says what the run did.
        let mut transcript = Vec::new();
        let mut team_run = None;
        let (title, agent, provider, conversation_id) = match chat_store.get(&id) {
            Ok(chat) => {
                transcript = transcript_spans(&chat);
                team_run = chat.team.clone();
                let agent = chat.agent.clone();
                // The agent's own ids are what its traces carry, not the conversation's.
                agent_ids.extend(
                    chat.turns
                        .iter()
                        .map(|turn| turn.agent_session.clone())
                        .filter(|session| !session.is_empty()),
                );
                (chat.title, agent.clone(), agent, Some(chat.id))
            }
            Err(ChatSessionError::NotFound(_)) => agent_sessions
                .iter()
                .find(|session| session.id == id)
                .map(|session| {
                    (
                        session.title.clone(),
                        session.provider.clone(),
                        session.provider.clone(),
                        None,
                    )
                })
                .unwrap_or_else(|| {
                    (
                        "Unknown session".into(),
                        String::new(),
                        String::new(),
                        Some(id.clone()),
                    )
                }),
            Err(error) => return Err(error.into()),
        };

        let keys = correlation_keys(&id, conversation_id.as_deref(), &agent_ids);
        let matches = |span: &TraceSpan| {
            span.conversation_id
                .as_deref()
                .is_some_and(|value| keys.iter().any(|key| value == key))
                || span
                    .session_id
                    .as_deref()
                    .is_some_and(|value| keys.iter().any(|key| value == key))
        };
        // An opencode sub-agent runs in its own session inside the same trace, so the whole trace
        // belongs to the run as soon as one of its spans does.
        let traces: BTreeSet<&str> = spans
            .iter()
            .filter(|span| matches(span))
            .map(|span| span.trace_id.as_str())
            .collect();
        let recorded: Vec<TraceSpan> = spans
            .iter()
            .filter(|span| {
                matches(span)
                    || (crate::telemetry::is_opencode(span)
                        && traces.contains(span.trace_id.as_str()))
            })
            .cloned()
            .collect();
        // fluid's own run spans give timing to every run; the provider's spans, when it exported
        // any, show its turns and calls; otherwise the stored transcript does.
        let (runs, exported): (Vec<TraceSpan>, Vec<TraceSpan>) = recorded
            .into_iter()
            .partition(crate::agents::run_span::is_run_span);
        // Which members ran is read from their run spans, never from the team's configuration.
        let team = team_run
            .as_ref()
            .map(|team| fluid_core::team_usage(team, &runs));
        let exported =
            crate::telemetry::nest_opencode_subagents(crate::telemetry::adapt_claude(exported));
        let session_spans: Vec<TraceSpan> = assemble_spans(runs, exported, transcript)
            .into_iter()
            .filter(|span| seen_spans.insert(span.span_id.clone()))
            .collect();
        let start_ms = session_spans.first().map_or(0, |span| span.start_ms);
        let end_ms = session_spans.last().map_or(0, |span| span.end_ms);
        sessions.push(TraceSession {
            id,
            title,
            agent,
            provider,
            conversation_id,
            start_ms,
            end_ms,
            team,
        });
        selected.extend(session_spans);
    }
    selected.sort_by_key(|span| span.start_ms);

    let trace = SessionTrace {
        sessions,
        spans: selected,
    };
    Ok(Json(build_session_graph(&trace, &options)))
}

/// Conversation and agent ids recorded by the runs of one task, used as the review scope.
#[derive(Default)]
struct ReviewScope {
    conversations: BTreeSet<String>,
    agents: BTreeSet<String>,
}

impl ReviewScope {
    fn allows(&self, id: &str) -> bool {
        self.conversations.contains(id) || self.agents.contains(id)
    }
}

fn review_scope(chat_store: &ChatSessionStore, task_key: &str) -> Result<ReviewScope, ApiError> {
    let mut scope = ReviewScope::default();
    for summary in chat_store.list()? {
        if summary.task_key != task_key {
            continue;
        }
        scope.conversations.insert(summary.id.clone());
        for turn in chat_store.get(&summary.id)?.turns {
            if !turn.agent_session.is_empty() {
                scope.agents.insert(turn.agent_session);
            }
        }
    }
    Ok(scope)
}

fn correlation_keys(id: &str, conversation_id: Option<&str>, agent_ids: &[String]) -> Vec<String> {
    let mut keys = BTreeSet::new();
    keys.insert(id.to_string());
    keys.insert(safe_id(id));
    for agent in agent_ids {
        keys.insert(agent.clone());
        keys.insert(safe_id(agent));
    }
    if let Some(conversation) = conversation_id {
        keys.insert(conversation.to_string());
        keys.insert(safe_id(conversation));
    }
    keys.into_iter().filter(|key| !key.is_empty()).collect()
}

fn parse_ids(value: &str, max: usize, name: &str) -> Result<Vec<String>, ApiError> {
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
