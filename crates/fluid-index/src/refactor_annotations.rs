//! The `refactorings` annotation producer (ADR-0086 §2): Model's steps as ADR-0066 `fold`s and `chip`s.
//!
//! A fold is offered only when the producer is certain the hunk is noise: the step is `exact`, not
//! approximate, and every changed line of the hunk is inside the step's own region and inside Model's
//! `spans`. A fold that would not be `exact` is not emitted at all (ADR-0066 draws it open). Every step
//! gets one chip carrying its `confidence` and `approximate`.

use fluid_core::{
    DiffLine, DiffLineKind, FileDiff,
    plugins::result_shapes::{
        Annotation, AnnotationKind, AnnotationSide, Confidence, FoldReason, PluginAnnotations,
    },
};

use crate::refactor_report::{Preserves, Refactorings, Role, Step};

/// Id of the producer, shown on hover.
pub const SOURCE: &str = "refactorings";
/// Annotations kept in one answer (ADR-0066 size limits); the rest stay counted in `total`.
pub const MAX_ANNOTATIONS: usize = 5_000;

/// A run of changed lines of one file: its new-side and old-side line numbers (1-based).
struct Hunk {
    new: Vec<u32>,
    old: Vec<u32>,
    removed_text: Vec<String>,
    added_text: Vec<String>,
}

fn hunks(file: &FileDiff) -> Vec<Hunk> {
    let mut out: Vec<Hunk> = Vec::new();
    let mut open = false;
    for DiffLine {
        kind,
        old,
        new,
        text,
    } in &file.lines
    {
        match kind {
            DiffLineKind::Add | DiffLineKind::Del => {
                if !open {
                    out.push(Hunk {
                        new: Vec::new(),
                        old: Vec::new(),
                        removed_text: Vec::new(),
                        added_text: Vec::new(),
                    });
                    open = true;
                }
                let hunk = out.last_mut().expect("opened above");
                if *kind == DiffLineKind::Add {
                    hunk.new.extend(new);
                    hunk.added_text.push(text.clone());
                } else {
                    hunk.old.extend(old);
                    hunk.removed_text.push(text.clone());
                }
            }
            DiffLineKind::Ctx | DiffLineKind::Hunk => open = false,
        }
    }
    out
}

fn inside(lines: &[u32], ranges: &[(u32, u32)]) -> bool {
    lines
        .iter()
        .all(|line| ranges.iter().any(|&(a, b)| (a + 1..=b + 1).contains(line)))
}

fn region(role: &Option<Role>) -> Vec<(u32, u32)> {
    role.as_ref().and_then(Role::lines).into_iter().collect()
}

fn is_move(step: &Step) -> bool {
    step.ops.iter().any(|op| op.starts_with("move"))
}

fn reason(step: &Step) -> Option<FoldReason> {
    if is_move(step) {
        Some(FoldReason::Move)
    } else if step.ops.iter().any(|op| op == "rename") {
        Some(FoldReason::Rename)
    } else {
        None
    }
}

fn quoted(role: &Option<Role>) -> String {
    role.as_ref()
        .and_then(|r| r.name.as_deref())
        .unwrap_or("?")
        .to_string()
}

/// "Moved from `src/a/s.ts`", "Renamed from `get`" (both for a composite).
fn label(step: &Step) -> String {
    let name = |r: &Option<Role>| r.as_ref().and_then(|r| r.name.clone());
    let file = |r: &Option<Role>| r.as_ref().and_then(|r| r.file.clone());
    let (src_file, dst_file) = (file(&step.source), file(&step.target));
    let mut parts = Vec::new();
    if is_move(step) && src_file != dst_file {
        let from = src_file.unwrap_or_else(|| quoted(&step.source));
        parts.push(format!("Moved from `{from}`"));
    }
    if step.ops.iter().any(|op| op == "rename") {
        let from = name(&step.source).unwrap_or_else(|| quoted(&step.source));
        parts.push(format!("Renamed from `{from}`"));
    }
    if parts.is_empty() {
        parts.push(format!("{} (refactoring)", step.ops.join(" + ")));
    }
    parts.join(", ")
}

fn detail(step: &Step) -> Option<String> {
    let mut lines: Vec<String> = step
        .evidence
        .iter()
        .map(|e| {
            let kind = e.kind.replace('_', " ");
            match (e.shown, e.total, e.value) {
                (Some(shown), Some(total), _) => format!("{kind}: {shown} of {total}"),
                (_, _, Some(value)) => format!("{kind}: {value:.2}"),
                _ => kind,
            }
        })
        .collect();
    // `unknown` renders as nothing, never "safe"; `true` is "references updated", never "safe refactoring".
    match step.preserves {
        Preserves::True => lines.push("references updated (resolved)".into()),
        Preserves::False => lines.push(format!(
            "a reference was lost{}",
            step.behaviour_reason
                .as_deref()
                .map(|r| format!(": {r}"))
                .unwrap_or_default()
        )),
        Preserves::Unknown => {}
    }
    (!lines.is_empty()).then(|| lines.join("; "))
}

fn annotation(
    step: &Step,
    path: &str,
    side: AnnotationSide,
    (line, end): (u32, Option<u32>),
    kind: AnnotationKind,
    text: String,
) -> Annotation {
    Annotation {
        id: format!(
            "{SOURCE}:{}:{}:{path}:{line}",
            step.id,
            if kind == AnnotationKind::Fold {
                "fold"
            } else {
                "chip"
            }
        ),
        path: path.to_string(),
        side,
        line,
        end_line: end,
        kind,
        label: text.chars().take(80).collect(),
        detail: (kind == AnnotationKind::Chip)
            .then(|| detail(step))
            .flatten()
            .map(|d| d.chars().take(500).collect()),
        fold_reason: (kind == AnnotationKind::Fold)
            .then(|| reason(step))
            .flatten(),
        // `approximate: true` forbids `exact` (ADR-0066), whatever the step says.
        confidence: if step.approximate && step.confidence == Confidence::Exact {
            Confidence::Likely
        } else {
            step.confidence
        },
        approximate: step.approximate,
        source: SOURCE.to_string(),
    }
}

/// Replaces whole-identifier occurrences of `from` by `to`.
fn substitute(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_string();
    }
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut before: Option<char> = None;
    while let Some(at) = rest.find(from) {
        let prev = rest[..at].chars().next_back().or(before);
        let after = rest[at + from.len()..].chars().next();
        out.push_str(&rest[..at]);
        if prev.is_some_and(ident) || after.is_some_and(ident) {
            out.push_str(from);
        } else {
            out.push_str(to);
        }
        before = from.chars().next_back();
        rest = &rest[at + from.len()..];
    }
    out.push_str(rest);
    out
}

/// A hunk whose removed lines equal its added lines once the step's old name is replaced by the new one:
/// an edited call site that changed by the rename alone.
fn is_call_site_update(hunk: &Hunk, step: &Step) -> bool {
    let (Some(from), Some(to)) = (
        step.source.as_ref().and_then(|r| r.name.as_deref()),
        step.target.as_ref().and_then(|r| r.name.as_deref()),
    ) else {
        return false;
    };
    from != to
        && !hunk.removed_text.is_empty()
        && hunk.removed_text.len() == hunk.added_text.len()
        && hunk
            .removed_text
            .iter()
            .zip(&hunk.added_text)
            .all(|(old, new)| substitute(old, from, to).trim() == new.trim())
}

/// The annotations of `found` over the change `files` (the diff of `base..head` without renames).
pub fn annotate(found: &Refactorings, files: &[FileDiff]) -> PluginAnnotations {
    let mut out: Vec<Annotation> = Vec::new();
    for step in &found.steps {
        chip(step, &mut out);
        if step.confidence == Confidence::Exact && !step.approximate {
            fold_step(step, found, files, &mut out);
        }
        if matches!(step.confidence, Confidence::Exact | Confidence::Likely)
            && step.ops.iter().any(|op| op == "rename")
        {
            call_sites(step, files, &mut out);
        }
    }
    out.sort_by(|a, b| (&a.path, a.line, &a.id).cmp(&(&b.path, b.line, &b.id)));
    out.dedup_by(|a, b| a.id == b.id);
    // Steps cut by Model's limit still count, so "N of M" never hides them.
    let cut = found.total.saturating_sub(found.shown);
    let total = u32::try_from(out.len())
        .unwrap_or(u32::MAX)
        .saturating_add(cut);
    out.truncate(MAX_ANNOTATIONS);
    PluginAnnotations {
        view: "annotations".into(),
        scope: found.scope.clone(),
        shown: u32::try_from(out.len()).unwrap_or(u32::MAX),
        total,
        annotations: out,
    }
}

fn chip(step: &Step, out: &mut Vec<Annotation>) {
    let Some(target) = step.target.as_ref().filter(|t| t.file.is_some()) else {
        return;
    };
    let path = target.file.as_deref().unwrap_or_default();
    let line = target.range.map_or(1, |r| r[0] + 1);
    out.push(annotation(
        step,
        path,
        AnnotationSide::New,
        (line, None),
        AnnotationKind::Chip,
        label(step),
    ));
}

fn fold_step(step: &Step, found: &Refactorings, files: &[FileDiff], out: &mut Vec<Annotation>) {
    if reason(step).is_none() {
        return;
    }
    let side_ok = |lines: &[u32], role: &Option<Role>, path: &str, after: bool| {
        lines.is_empty() || {
            let spans = found.spans.get(path);
            let span = spans.map_or(
                &[][..],
                |s| if after { &s.after[..] } else { &s.before[..] },
            );
            let same_file = role.as_ref().and_then(|r| r.file.as_deref()) == Some(path);
            same_file && inside(lines, &region(role)) && inside(lines, span)
        }
    };
    for file in files {
        let path = file.path.trim_start_matches('/');
        for hunk in hunks(file) {
            // Every changed line of the hunk, on both sides, is explained by this step.
            let folds = (!hunk.new.is_empty() || !hunk.old.is_empty())
                && side_ok(&hunk.new, &step.target, path, true)
                && side_ok(&hunk.old, &step.source, path, false);
            if !folds {
                continue;
            }
            let (side, lines) = if hunk.new.is_empty() {
                (AnnotationSide::Old, &hunk.old)
            } else {
                (AnnotationSide::New, &hunk.new)
            };
            out.push(annotation(
                step,
                path,
                side,
                (lines[0], Some(lines[lines.len() - 1])),
                AnnotationKind::Fold,
                label(step),
            ));
        }
    }
}

/// Call sites outside the step's own region, edited by the rename alone. Model's spans do not cover
/// them (ADR-0086), so fluid recognises them from the diff text; the annotation takes the step's
/// confidence, and is a fold only when that is `exact` and not approximate.
fn call_sites(step: &Step, files: &[FileDiff], out: &mut Vec<Annotation>) {
    let target = region(&step.target);
    let target_file = step.target.as_ref().and_then(|r| r.file.as_deref());
    for file in files {
        let path = file.path.trim_start_matches('/');
        for hunk in hunks(file) {
            let in_target = target_file == Some(path) && inside(&hunk.new, &target);
            if hunk.new.is_empty() || in_target || !is_call_site_update(&hunk, step) {
                continue;
            }
            let (first, last) = (hunk.new[0], hunk.new[hunk.new.len() - 1]);
            let from = step
                .source
                .as_ref()
                .and_then(|r| r.name.as_deref())
                .unwrap_or("?");
            let foldable = step.confidence == Confidence::Exact && !step.approximate;
            let (kind, end) = if foldable {
                (AnnotationKind::Fold, Some(last))
            } else {
                (AnnotationKind::Chip, None)
            };
            out.push(annotation(
                step,
                path,
                AnnotationSide::New,
                (first, end),
                kind,
                format!("Call site updated for rename of `{from}`"),
            ));
        }
    }
}

#[cfg(test)]
#[path = "refactor_annotations_tests.rs"]
mod tests;
