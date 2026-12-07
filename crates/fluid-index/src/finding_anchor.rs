//! Whether a finding's anchor resolves in the Model (#296): the "grounded" check. It reads the Model
//! only; no agent, no process. A file that merely exists does not ground a finding: an entity of the
//! Model must hold the anchored line.

use fluid_core::{Anchor, plugins::result_shapes::AnnotationSide};
use model_factory::core::Model;

/// The anchor of `path:line` on `side`. The Model describes the checked-out (new) code, so an
/// old-side line cannot be placed in it.
pub fn resolve_anchor(model: &Model, path: &str, side: AnnotationSide, line: u32) -> Anchor {
    if side == AnnotationSide::Old {
        return Anchor::Unresolved(
            "the anchor is on the old side of the diff, which the Model of the new code cannot place"
                .into(),
        );
    }
    let path = path.trim_start_matches("./");
    let mut best: Option<(u32, String)> = None;
    let mut in_file = false;
    for entity in model.entities() {
        if entity.external() || entity.file() != Some(path) {
            continue;
        }
        in_file = true;
        let Some(range) = entity.range() else {
            continue;
        };
        let (start, end) = (range.start_line + 1, range.end_line + 1);
        if (start..=end).contains(&line) {
            let span = end - start;
            if best.as_ref().is_none_or(|(narrowest, _)| span < *narrowest) {
                best = Some((span, entity.key().to_string()));
            }
        }
    }
    match best {
        Some((_, key)) => Anchor::Resolved(format!(
            "the anchor resolves in the Model: `{key}` holds line {line} of {path}"
        )),
        None if in_file => Anchor::Unresolved(format!(
            "{path} is in the Model but no entity holds line {line}"
        )),
        None => Anchor::Unresolved(format!("{path} is not in the Model")),
    }
}

#[cfg(test)]
#[path = "finding_anchor_tests.rs"]
mod tests;
