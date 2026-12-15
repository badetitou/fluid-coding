//! Joins the three span sources of one conversation into the tree the graph reads.
//!
//! - **Run spans** are written by fluid for every run: real start, end, provider, usage, failure.
//! - **Provider spans** are what the agent CLI exported (Claude, opencode): turns, tools, tokens.
//! - **Transcript spans** are rebuilt from the stored chat (see `transcript`): order, no timing.
//!
//! Provider spans win when there are any, and each of their roots is placed under the run that was
//! going when it started. Without them the transcript is used, and each of its last turns takes the
//! timing and usage of the matching run, so an agent with no telemetry still shows how long
//! each turn took and what it cost.

use std::collections::{BTreeMap, BTreeSet};

use super::model::TraceSpan;
use super::transcript_timing::TIMING_ATTRIBUTE;

/// How far before a run a provider span may start and still belong to it: the CLI's clock and the
/// server's are the same machine's, but its first span can be stamped before the spawn returns.
const START_SLACK_MS: i64 = 2_000;

pub fn assemble_spans(
    runs: Vec<TraceSpan>,
    provider: Vec<TraceSpan>,
    transcript: Vec<TraceSpan>,
) -> Vec<TraceSpan> {
    let mut runs = runs;
    runs.sort_by(|a, b| (a.start_ms, &a.span_id).cmp(&(b.start_ms, &b.span_id)));
    if !provider.is_empty() {
        let mut provider = name_subagents(provider, &transcript);
        nest_under_runs(&mut provider, &runs);
        runs.extend(provider);
        return runs;
    }
    if transcript.is_empty() {
        return runs;
    }
    time_transcript(transcript, runs)
}

/// A provider sub-agent span carrying the call id of a transcript sub-agent takes its label, which
/// names what the sub-agent was asked to do.
fn name_subagents(mut provider: Vec<TraceSpan>, transcript: &[TraceSpan]) -> Vec<TraceSpan> {
    let labels: BTreeMap<&str, &str> = transcript
        .iter()
        .filter(|span| span.operation == "invoke_agent")
        .filter_map(|span| Some((span.tool_call_id.as_deref()?, span.name.as_str())))
        .collect();
    for span in &mut provider {
        if span.operation != "invoke_agent" {
            continue;
        }
        if let Some(label) = span.tool_call_id.as_deref().and_then(|id| labels.get(id)) {
            span.name = (*label).to_string();
        }
    }
    provider
}

fn nest_under_runs(provider: &mut [TraceSpan], runs: &[TraceSpan]) {
    if runs.is_empty() {
        return;
    }
    let ids: BTreeSet<String> = provider.iter().map(|span| span.span_id.clone()).collect();
    for span in provider.iter_mut() {
        let has_parent = span
            .parent_span_id
            .as_deref()
            .is_some_and(|parent| ids.contains(parent));
        if has_parent {
            continue;
        }
        let owner = runs.iter().rev().find(|run| {
            run.start_ms - START_SLACK_MS <= span.start_ms && span.start_ms <= run.end_ms
        });
        if let Some(run) = owner {
            span.parent_span_id = Some(run.span_id.clone());
        }
    }
}

/// The last turns are the ones the recorded runs produced: older turns predate run recording, and
/// a turn whose run was never recorded is older than every recorded one.
fn time_transcript(mut transcript: Vec<TraceSpan>, runs: Vec<TraceSpan>) -> Vec<TraceSpan> {
    let turns: Vec<usize> = transcript
        .iter()
        .enumerate()
        .filter(|(_, span)| span.parent_span_id.is_none())
        .map(|(index, _)| index)
        .collect();
    let paired = turns.len().min(runs.len());
    let skipped_runs = runs.len() - paired;
    let mut used = vec![false; runs.len()];
    for (offset, &turn_index) in turns[turns.len() - paired..].iter().enumerate() {
        let run_index = skipped_runs + offset;
        let run = &runs[run_index];
        used[run_index] = true;
        let turn_id = transcript[turn_index].span_id.clone();
        let turn = &mut transcript[turn_index];
        turn.start_ms = run.start_ms;
        turn.end_ms = run.end_ms;
        turn.duration_ms = run.duration_ms;
        turn.tokens = run.tokens.clone();
        if turn.error_type.is_none() {
            turn.error_type = run.error_type.clone();
        }
        retime_descendants(&mut transcript, &turn_id, run.start_ms);
    }
    let mut spans: Vec<TraceSpan> = runs
        .into_iter()
        .zip(used)
        .filter(|(_, used)| !used)
        .map(|(run, _)| run)
        .collect();
    spans.extend(transcript);
    spans
}

/// Calls keep their transcript order inside the run's window: one millisecond apart from its start.
fn retime_descendants(spans: &mut [TraceSpan], root: &str, start_ms: i64) {
    let mut inside: BTreeSet<String> = BTreeSet::from([root.to_string()]);
    let mut step = 0i64;
    for span in spans.iter_mut() {
        let Some(parent) = span.parent_span_id.as_deref() else {
            continue;
        };
        if !inside.contains(parent) {
            continue;
        }
        inside.insert(span.span_id.clone());
        // A call with its own recorded time keeps it.
        if span.attributes.iter().any(|a| a.key == TIMING_ATTRIBUTE) {
            continue;
        }
        step = step.saturating_add(1);
        span.start_ms = start_ms.saturating_add(step);
        span.end_ms = span.start_ms;
    }
}
