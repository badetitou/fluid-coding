//! The span forest: parent links that exist in the trace, the root of each span, the subagent it
//! runs in, and whether a chat span sits below it. Cycles are cut, never followed.

use super::super::model::TraceSpan;
use super::super::resolve::{parents, resolve_roots};

pub(super) fn at<T: Copy>(values: &[T], index: usize, default: T) -> T {
    values.get(index).copied().unwrap_or(default)
}

pub(super) fn put<T>(values: &mut [T], index: usize, value: T) {
    if let Some(slot) = values.get_mut(index) {
        *slot = value;
    }
}

pub(super) struct Tree {
    pub parent: Vec<Option<usize>>,
    pub root: Vec<usize>,
    /// The nearest enclosing nested `invoke_agent` (the span itself when it is one).
    pub agent: Vec<Option<usize>>,
    /// True when a `chat` span is a descendant.
    pub chat_below: Vec<bool>,
}

impl Tree {
    pub(super) fn build(spans: &[TraceSpan]) -> Self {
        let mut parent = parents(spans);
        resolve_roots(&mut parent);
        let (root, agent) = roots_and_agents(spans, &parent);
        let chat_below = chat_below(spans, &parent);
        Self {
            parent,
            root,
            agent,
            chat_below,
        }
    }

    pub(super) fn is_root(&self, index: usize) -> bool {
        at(&self.parent, index, None).is_none()
    }
}

fn roots_and_agents(
    spans: &[TraceSpan],
    parent: &[Option<usize>],
) -> (Vec<usize>, Vec<Option<usize>>) {
    let count = spans.len();
    let mut root: Vec<usize> = (0..count).collect();
    let mut agent: Vec<Option<usize>> = vec![None; count];
    let mut done = vec![false; count];
    for start in 0..count {
        let mut path = Vec::new();
        let mut current = start;
        while !at(&done, current, true) {
            path.push(current);
            match at(parent, current, None) {
                Some(next) => current = next,
                None => break,
            }
        }
        for &node in path.iter().rev() {
            if let Some(up) = at(parent, node, None) {
                let top = at(&root, up, node);
                put(&mut root, node, top);
                let nested = spans
                    .get(node)
                    .is_some_and(|span| span.operation == "invoke_agent");
                let found = if nested {
                    Some(node)
                } else {
                    at(&agent, up, None)
                };
                put(&mut agent, node, found);
            }
            put(&mut done, node, true);
        }
    }
    (root, agent)
}

fn chat_below(spans: &[TraceSpan], parent: &[Option<usize>]) -> Vec<bool> {
    let mut below = vec![false; spans.len()];
    for (index, span) in spans.iter().enumerate() {
        if span.operation != "chat" {
            continue;
        }
        let mut up = at(parent, index, None);
        while let Some(ancestor) = up {
            if at(&below, ancestor, true) {
                break;
            }
            put(&mut below, ancestor, true);
            up = at(parent, ancestor, None);
        }
    }
    below
}
