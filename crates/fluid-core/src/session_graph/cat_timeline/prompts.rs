//! One prompt per parentless span (one turn each), with the tokens, model and cost of its turn.

use std::collections::BTreeMap;

use super::super::model::{TokenUsage, TraceSpan};
use super::context::{Ctx, figure, money, usd};
use super::error::CatError;
use super::types::CatPrompt;

pub(super) struct Prompts {
    pub list: Vec<CatPrompt>,
    /// Prompt index of each span's root.
    pub of_root: BTreeMap<usize, usize>,
    /// Cost counted per output session.
    pub session_costs: Vec<f64>,
}

#[derive(Default)]
struct Turn {
    tk: [u64; 6],
    cost: f64,
    response_models: BTreeMap<String, u64>,
    request_models: BTreeMap<String, u64>,
}

/// CAT's input excludes the cache traffic that ADR-0085 says `input` includes; never below 0.
pub(super) fn plain_input(tokens: &TokenUsage) -> u64 {
    tokens
        .input
        .saturating_sub(tokens.cache_read)
        .saturating_sub(tokens.cache_write)
}

/// A span counts once toward its turn: every `chat` span, and a root's own figures unless the root
/// is an `invoke_agent` with a `chat` below it (its run tokens would double the chat tokens).
fn counted(ctx: &Ctx, index: usize, span: &TraceSpan) -> bool {
    span.operation == "chat"
        || (ctx.tree.is_root(index)
            && !(span.operation == "invoke_agent"
                && ctx.tree.chat_below.get(index).copied().unwrap_or(false)))
}

fn named(model: &Option<String>) -> Option<&str> {
    model.as_deref().filter(|model| !model.is_empty())
}

pub(super) fn build(ctx: &Ctx, sessions: usize) -> Result<Prompts, CatError> {
    let mut turns: BTreeMap<usize, Turn> = BTreeMap::new();
    let mut session_costs = vec![0.0; sessions];
    for (index, span) in ctx.spans.iter().enumerate() {
        if !counted(ctx, index, span) {
            continue;
        }
        let root = ctx.tree.root.get(index).copied().unwrap_or(index);
        let turn = turns.entry(root).or_default();
        if let Some(tokens) = &span.tokens {
            let figures = [
                plain_input(tokens),
                tokens.output,
                tokens.cache_read,
                tokens.cache_write,
                0,
                tokens.reasoning_output,
            ];
            for (total, add) in turn.tk.iter_mut().zip(figures) {
                *total = figure(total.saturating_add(add));
            }
            if span.operation == "chat" {
                turn.tk[4] = figure(turn.tk[4].saturating_add(1));
            }
        }
        let cost = usd(span);
        turn.cost += cost;
        if let Some(total) = session_costs.get_mut(ctx.session_of(index)) {
            *total += cost;
        }
        if let Some(model) = named(&span.response_model) {
            *turn.response_models.entry(model.to_string()).or_default() += 1;
        }
        if let Some(model) = named(&span.request_model) {
            *turn.request_models.entry(model.to_string()).or_default() += 1;
        }
    }
    let mut list = Vec::new();
    let mut of_root = BTreeMap::new();
    for &index in &ctx.order {
        if !ctx.tree.is_root(index) {
            continue;
        }
        let Some(span) = ctx.span(index) else {
            continue;
        };
        let turn = turns.remove(&index).unwrap_or_default();
        of_root.insert(index, list.len());
        list.push(CatPrompt {
            s: ctx.session_of(index),
            t: ctx.time(span.start_ms)?,
            e: ctx.time(span.end_ms.max(span.start_ms))?,
            k: 0,
            x: String::new(),
            br: String::new(),
            tk: turn.tk,
            m: most_used(if turn.response_models.is_empty() {
                &turn.request_models
            } else {
                &turn.response_models
            }),
            c: money(turn.cost),
        });
    }
    Ok(Prompts {
        list,
        of_root,
        session_costs,
    })
}

/// The most used model; the first by name on a tie.
fn most_used(models: &BTreeMap<String, u64>) -> String {
    let mut best: Option<(&String, u64)> = None;
    for (name, &count) in models {
        if best.is_none_or(|(_, top)| count > top) {
            best = Some((name, count));
        }
    }
    best.map(|(name, _)| name.clone()).unwrap_or_default()
}
