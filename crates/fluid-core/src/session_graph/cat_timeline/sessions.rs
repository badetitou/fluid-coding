//! Which session each span belongs to, and the `sessions` list.

use std::collections::{BTreeMap, BTreeSet};

use super::super::model::{SessionTrace, TraceSession};
use super::super::resolve::first_ids;
use super::context::{Ctx, money};
use super::error::CatError;
use super::tree::{Tree, at, put};
use super::types::CatSession;

/// For each span its index in `trace.sessions`, and the sessions that hold at least one span.
pub(super) struct Lanes {
    pub of_span: Vec<usize>,
    pub kept: Vec<usize>,
}

/// A span belongs to the session its `session_id` or `conversation_id` names (as a session id or a
/// conversation id), else to the session
/// of its root, else to the first session (the same rule as the graph). `None` without a session.
pub(super) fn assign(trace: &SessionTrace, tree: &Tree) -> Option<Lanes> {
    if trace.sessions.is_empty() {
        return None;
    }
    let by_id = first_ids(
        trace
            .sessions
            .iter()
            .enumerate()
            .map(|(index, session)| (session.id.as_str(), index)),
    );
    let by_conversation = first_ids(
        trace
            .sessions
            .iter()
            .enumerate()
            .filter_map(|(index, session)| Some((session.conversation_id.as_deref()?, index))),
    );
    let own = |index: usize| {
        let span = trace.spans.get(index)?;
        let find = |key: Option<&str>| {
            let key = key?;
            by_id.get(key).or_else(|| by_conversation.get(key)).copied()
        };
        find(span.session_id.as_deref()).or_else(|| find(span.conversation_id.as_deref()))
    };
    let of_span: Vec<usize> = (0..trace.spans.len())
        .map(|index| {
            own(index)
                .or_else(|| own(at(&tree.root, index, index)))
                .unwrap_or(0)
        })
        .collect();
    let used: BTreeSet<usize> = of_span.iter().copied().collect();
    let kept = (0..trace.sessions.len())
        .filter(|index| used.contains(index))
        .collect();
    Some(Lanes { of_span, kept })
}

/// Output index of each span's session.
pub(super) fn output_indexes(lanes: &Lanes) -> Vec<usize> {
    let position: BTreeMap<usize, usize> = lanes
        .kept
        .iter()
        .enumerate()
        .map(|(out, &original)| (original, out))
        .collect();
    lanes
        .of_span
        .iter()
        .map(|original| position.get(original).copied().unwrap_or(0))
        .collect()
}

/// Keeps `[A-Za-z0-9_-]`, which is `[\w-]` in CAT's pattern.
fn word(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        .collect()
}

/// `base`, or `base` extended by the session's index until it is unique in `used`.
fn unique(base: String, index: usize, used: &mut BTreeSet<String>) -> String {
    let mut candidate = base;
    while !used.insert(candidate.clone()) {
        candidate = format!("{candidate}-{index}");
    }
    candidate
}

pub(super) fn build(
    ctx: &Ctx,
    trace: &SessionTrace,
    lanes: &Lanes,
    costs: &[f64],
) -> Result<Vec<CatSession>, CatError> {
    let mut range: Vec<Option<(i64, i64)>> = vec![None; lanes.kept.len()];
    for (index, span) in ctx.spans.iter().enumerate() {
        let start = ctx.time(span.start_ms)?;
        let end = ctx.time(span.end_ms.max(span.start_ms))?;
        let slot = ctx.session_of(index);
        let merged = match at(&range, slot, None) {
            Some((low, high)) => (low.min(start), high.max(end)),
            None => (start, end),
        };
        put(&mut range, slot, Some(merged));
    }
    let mut ids = BTreeSet::new();
    let mut uids = BTreeSet::new();
    let mut sessions = Vec::with_capacity(lanes.kept.len());
    for (out, &original) in lanes.kept.iter().enumerate() {
        let session = trace.sessions.get(original).ok_or_else(|| {
            CatError::range(format!("session {original} is missing from the trace"))
        })?;
        let (a, b) = at(&range, out, None).unwrap_or((0, 0));
        sessions.push(CatSession {
            id: short_id(session, original, &mut ids),
            uid: whole_id(session, original, &mut uids),
            host: (session.provider == "codex").then(|| "codex".to_string()),
            title: session.title.clone(),
            p: 0,
            entry: session.agent.clone(),
            a,
            b,
            cost: money(at(costs, out, 0.0)),
        });
    }
    Ok(sessions)
}

fn short_id(session: &TraceSession, index: usize, used: &mut BTreeSet<String>) -> String {
    let whole = word(&session.id);
    // CAT's schema: the first 8 characters of the UUID; of a Codex thread's (which start with
    // its time) the last 8.
    let base: String = if session.provider == "codex" {
        let count = whole.chars().count();
        whole.chars().skip(count.saturating_sub(8)).collect()
    } else {
        whole.chars().take(8).collect()
    };
    let base = if base.is_empty() {
        index.to_string()
    } else {
        base
    };
    unique(base, index, used)
}

fn whole_id(session: &TraceSession, index: usize, used: &mut BTreeSet<String>) -> String {
    let mut base = word(&session.id);
    if base.is_empty() {
        base = session
            .conversation_id
            .as_deref()
            .map(word)
            .unwrap_or_default();
    }
    if base.is_empty() {
        base = index.to_string();
    }
    unique(base, index, used)
}
