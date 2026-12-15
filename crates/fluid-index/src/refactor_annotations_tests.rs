//! The `refactorings` producer on synthetic steps and diffs (ADR-0086).

use fluid_core::{DiffStatus, plugins::result_shapes::Confidence};

use super::*;
use crate::refactor_report::{Evidence, Spans};

fn role(file: &str, name: &str, range: Option<[u32; 4]>) -> Option<Role> {
    Some(Role {
        key: format!("k:{name}"),
        file: Some(file.into()),
        range,
        name: Some(name.into()),
    })
}

fn rename(confidence: Confidence, approximate: bool) -> Step {
    Step {
        id: "s1".into(),
        ops: vec!["rename".into()],
        confidence,
        approximate,
        source: role("a.ts", "get", Some([0, 0, 2, 1])),
        target: role("a.ts", "fetch", Some([0, 0, 2, 1])),
        evidence: vec![Evidence {
            kind: "callers_retargeted".into(),
            shown: Some(1),
            total: Some(1),
            value: None,
        }],
        preserves: Preserves::Unknown,
        behaviour_reason: None,
    }
}

fn diff(path: &str, removed: &str, added: &str, line: u32) -> FileDiff {
    let l = |kind, old, new, text: &str| DiffLine {
        kind,
        old,
        new,
        text: text.into(),
    };
    FileDiff {
        path: path.into(),
        status: DiffStatus::Modified,
        additions: 1,
        deletions: 1,
        lines: vec![
            l(DiffLineKind::Hunk, None, None, "@@"),
            l(DiffLineKind::Del, Some(line), None, removed),
            l(DiffLineKind::Add, None, Some(line), added),
        ],
    }
}

fn found(step: Step, spans: &[(&str, (u32, u32))]) -> Refactorings {
    Refactorings {
        version: 1,
        scope: "test".into(),
        shown: 1,
        total: 3,
        steps: vec![step],
        spans: spans
            .iter()
            .map(|(f, s)| {
                (
                    f.to_string(),
                    Spans {
                        before: vec![*s],
                        after: vec![*s],
                    },
                )
            })
            .collect(),
    }
}

#[test]
fn an_exact_rename_folds_its_own_hunk_and_a_caller_line_that_changed_by_the_rename_alone() {
    let files = vec![
        diff("a.ts", "function get() {", "function fetch() {", 1),
        diff("b.ts", "  return get(1);", "  return fetch(1);", 7),
    ];
    let answer = annotate(
        &found(rename(Confidence::Exact, false), &[("a.ts", (0, 2))]),
        &files,
    );
    let folds: Vec<_> = answer
        .annotations
        .iter()
        .filter(|a| a.kind == AnnotationKind::Fold)
        .map(|a| (a.path.as_str(), a.fold_reason))
        .collect();
    assert_eq!(
        folds,
        [
            ("a.ts", Some(FoldReason::Rename)),
            ("b.ts", Some(FoldReason::Rename))
        ]
    );
    // Steps Model cut still count: 1 chip + 2 folds listed, 2 steps not listed.
    assert_eq!((answer.shown, answer.total), (3, 5));
}

#[test]
fn a_caller_line_with_another_edit_or_a_longer_identifier_is_not_a_rename() {
    let files = vec![
        diff("b.ts", "  return get(1);", "  return fetch(2);", 7),
        diff("c.ts", "  return budget(1);", "  return budfetch(1);", 3),
    ];
    let answer = annotate(&found(rename(Confidence::Exact, false), &[]), &files);
    assert!(
        answer
            .annotations
            .iter()
            .all(|a| a.path != "b.ts" && a.path != "c.ts"),
        "{answer:#?}"
    );
}

#[test]
fn a_likely_or_approximate_step_never_folds_and_wording_never_says_safe() {
    let files = vec![
        diff("a.ts", "function get() {", "function fetch() {", 1),
        diff("b.ts", "  return get(1);", "  return fetch(1);", 7),
    ];
    let spans = [("a.ts", (0, 2))];
    for step in [
        rename(Confidence::Likely, true),
        rename(Confidence::Exact, true),
    ] {
        let answer = annotate(&found(step, &spans), &files);
        assert!(
            answer
                .annotations
                .iter()
                .all(|a| a.kind == AnnotationKind::Chip)
        );
        assert!(
            answer
                .annotations
                .iter()
                .all(|a| !(a.approximate && a.confidence == Confidence::Exact))
        );
        let text = format!("{answer:?}").to_lowercase();
        assert!(!text.contains("safe"), "{text}");
    }
}

#[test]
fn behaviour_wording() {
    let mut step = rename(Confidence::Exact, false);
    step.evidence.clear();
    assert_eq!(detail(&step), None, "unknown renders as nothing");
    step.preserves = Preserves::True;
    assert_eq!(
        detail(&step).as_deref(),
        Some("references updated (resolved)")
    );
}
