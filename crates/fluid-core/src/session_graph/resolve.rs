//! Deterministic parent/lane resolution plus small pure helpers shared by the layout modules.

use std::collections::{BTreeMap, BTreeSet};

use super::model::{SessionTrace, TokenUsage, TraceSpan};

pub(super) const LANE_WIDTH: f64 = 420.0;
pub(super) const Y_STEP: f64 = 120.0;

pub(super) fn reserve(base: String, used: &mut BTreeSet<String>) -> String {
    if used.insert(base.clone()) {
        return base;
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}#{suffix}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        suffix = suffix.saturating_add(1);
    }
}

pub(super) fn first_ids<'a>(
    pairs: impl IntoIterator<Item = (&'a str, usize)>,
) -> BTreeMap<&'a str, usize> {
    let mut map = BTreeMap::new();
    for (key, lane) in pairs {
        if !key.is_empty() {
            map.entry(key).or_insert(lane);
        }
    }
    map
}

pub(super) fn parents(spans: &[TraceSpan]) -> Vec<Option<usize>> {
    let by_id = first_ids(
        spans
            .iter()
            .enumerate()
            .map(|(i, span)| (span.span_id.as_str(), i)),
    );
    spans
        .iter()
        .map(|span| {
            span.parent_span_id
                .as_deref()
                .and_then(|id| by_id.get(id).copied())
        })
        .collect()
}

pub(super) fn resolve_roots(parents: &mut [Option<usize>]) -> Vec<Option<usize>> {
    let mut state = vec![0u8; parents.len()];
    let mut roots = vec![None; parents.len()];
    for start in 0..parents.len() {
        if state[start] == 2 {
            continue;
        }
        let mut path = Vec::new();
        let mut current = start;
        let mut base = None;
        let mut cycle_at = None;
        loop {
            match state[current] {
                2 => {
                    base = roots[current];
                    break;
                }
                1 => {
                    cycle_at = path.iter().position(|&node| node == current);
                    break;
                }
                _ => {
                    state[current] = 1;
                    path.push(current);
                    match parents[current] {
                        Some(parent) => current = parent,
                        None => break,
                    }
                }
            }
        }
        if let Some(position) = cycle_at {
            let cycle_root = path[position];
            parents[cycle_root] = None;
            roots[cycle_root] = None;
            state[cycle_root] = 2;
            for offset in (position + 1)..path.len() {
                roots[path[offset]] = Some(path[offset - 1]);
                state[path[offset]] = 2;
            }
            let mut ancestor = Some(cycle_root);
            for offset in (0..position).rev() {
                roots[path[offset]] = ancestor;
                state[path[offset]] = 2;
                ancestor = Some(path[offset]);
            }
        } else {
            let mut ancestor = base;
            for &node in path.iter().rev() {
                roots[node] = ancestor;
                state[node] = 2;
                ancestor = Some(node);
            }
        }
    }
    roots
}

pub(super) fn resolve_order(
    spans: &[TraceSpan],
    parents: &[Option<usize>],
    roots: &[Option<usize>],
) -> (Vec<usize>, Vec<u32>) {
    let mut children: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, parent) in parents.iter().enumerate() {
        if let Some(parent) = parent {
            children.entry(*parent).or_default().push(index);
        }
    }
    let key = |index: usize| (spans[index].start_ms, spans[index].span_id.clone(), index);
    let mut starts: Vec<usize> = (0..spans.len()).filter(|&i| parents[i].is_none()).collect();
    starts.sort_by_key(|&i| key(i));
    let mut order = Vec::with_capacity(spans.len());
    let mut depths = vec![0u32; spans.len()];
    let mut seen = vec![false; spans.len()];
    for root in starts {
        let mut stack = vec![(root, 0u32)];
        while let Some((index, depth)) = stack.pop() {
            if seen[index] {
                continue;
            }
            seen[index] = true;
            order.push(index);
            depths[index] = depth;
            let mut kids = children.get(&index).cloned().unwrap_or_default();
            kids.sort_by_key(|&kid| key(kid));
            for kid in kids.into_iter().rev() {
                stack.push((kid, depth.saturating_add(1)));
            }
        }
    }
    for (index, was_seen) in seen.iter().enumerate() {
        if !*was_seen {
            order.push(index);
        }
    }
    let _ = roots;
    (order, depths)
}

pub(super) fn assign_lanes(
    trace: &SessionTrace,
    sessions_by_id: &BTreeMap<&str, usize>,
    conversations: &BTreeMap<&str, usize>,
    parents: &[Option<usize>],
    roots: &[Option<usize>],
) -> Vec<usize> {
    (0..trace.spans.len())
        .map(|index| {
            let span = &trace.spans[index];
            lane_of(span, sessions_by_id, conversations)
                .or_else(|| {
                    let root = roots[index].unwrap_or(index);
                    lane_of(&trace.spans[root], sessions_by_id, conversations)
                })
                .or_else(|| {
                    parents[index].and_then(|parent| {
                        lane_of(&trace.spans[parent], sessions_by_id, conversations)
                    })
                })
                .unwrap_or(0)
        })
        .collect()
}

fn lane_of(
    span: &TraceSpan,
    sessions_by_id: &BTreeMap<&str, usize>,
    conversations: &BTreeMap<&str, usize>,
) -> Option<usize> {
    span.session_id
        .as_deref()
        .and_then(|id| sessions_by_id.get(id).copied())
        .or_else(|| {
            span.conversation_id
                .as_deref()
                .and_then(|id| conversations.get(id).copied())
        })
}

pub(super) fn session_for_span(span: &TraceSpan, lane: usize, trace: &SessionTrace) -> String {
    span.session_id
        .clone()
        .or_else(|| span.conversation_id.clone())
        .or_else(|| {
            trace.sessions.get(lane).map(|session| {
                session
                    .conversation_id
                    .clone()
                    .unwrap_or_else(|| session.id.clone())
            })
        })
        .unwrap_or_default()
}

pub(super) fn lane_totals(
    trace: &SessionTrace,
    lanes: &[usize],
    count: usize,
) -> Vec<(u64, Option<TokenUsage>)> {
    let mut totals = vec![(0u64, None); count.max(1)];
    for (index, &lane) in lanes.iter().enumerate() {
        if let Some(span) = trace.spans.get(index) {
            if let Some(total) = totals.get_mut(lane) {
                total.0 = total.0.saturating_add(span.duration_ms);
                add_tokens(&mut total.1, span.tokens.as_ref());
            }
        }
    }
    totals
}

pub(super) fn add_tokens(target: &mut Option<TokenUsage>, source: Option<&TokenUsage>) {
    if let Some(source) = source {
        let tokens = target.get_or_insert_with(TokenUsage::default);
        tokens.input = tokens.input.saturating_add(source.input);
        tokens.output = tokens.output.saturating_add(source.output);
        tokens.cache_read = tokens.cache_read.saturating_add(source.cache_read);
        tokens.cache_write = tokens.cache_write.saturating_add(source.cache_write);
        tokens.reasoning_output = tokens
            .reasoning_output
            .saturating_add(source.reasoning_output);
    }
}

pub(super) fn span_identity(span: &TraceSpan, index: usize) -> String {
    if span.span_id.trim().is_empty() {
        format!("span-{index}")
    } else {
        span.span_id.clone()
    }
}

pub(super) fn span_kind(span: &TraceSpan, nested: bool) -> &'static str {
    match span.operation.as_str() {
        "invoke_agent" => {
            if nested {
                "subagent"
            } else {
                "session"
            }
        }
        "chat" | "inference" | "completion" | "text_completion" => "turn",
        "exception" => "exception",
        _ => "message",
    }
}

pub(super) fn dimensions(kind: &str) -> (f64, f64) {
    match kind {
        "subagent" => (320.0, 112.0),
        "tool" => (180.0, 48.0),
        _ => (240.0, 80.0),
    }
}

pub(super) fn lane_u32(lane: usize) -> u32 {
    u32::try_from(lane).unwrap_or(u32::MAX)
}
