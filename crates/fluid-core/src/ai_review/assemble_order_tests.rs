//! Caps, ordering, wording and the shape of what `assemble` lists (#319); the checks are in `assemble_tests.rs`.

use super::*;
use crate::ai_review::{
    parse_answer, select_diff,
    test_support::{added, deleted, files, modified, renamed},
};

struct Case {
    files: Vec<FileDiff>,
    budget: AiReviewBudget,
    rates: BTreeMap<String, f64>,
}

fn case() -> Case {
    Case {
        files: files(&[
            modified("src/a.rs"),
            deleted("src/gone.rs"),
            renamed("old/name.rs", "new/name.rs"),
            added("src/new.rs", 3),
        ]),
        budget: AiReviewBudget::default(),
        rates: BTreeMap::new(),
    }
}

fn item(rule: &str, path: &str, line: u32, side: &str, message: &str) -> String {
    format!(
        r#"{{"rule":"{rule}","path":"{path}","line":{line},"side":"{side}","message":"{message}","confidence":"high"}}"#
    )
}

fn run(case: &Case, items: &[String]) -> PluginFindings {
    let answer = format!(r#"{{"findings":[{}]}}"#, items.join(","));
    let selection = select_diff(&case.files, None, &case.budget).expect("selection");
    let input = AssembleInput {
        files: &case.files,
        selection: &selection,
        budget: &case.budget,
        rule_rates: &case.rates,
    };
    assemble(parse_answer(&answer).expect("parsed"), &input)
}

fn dropped(answer: &PluginFindings) -> FindingsDropped {
    answer.dropped.expect("dropped counts")
}

#[test]
fn the_cap_lists_the_first_findings_and_counts_the_rest() {
    let mut case = case();
    case.budget.max_findings = 2;
    let items: Vec<String> = (1..=3)
        .map(|n| {
            item(
                "correctness",
                "src/new.rs",
                n,
                "new",
                &format!("problem {n}"),
            )
        })
        .collect();
    let answer = run(&case, &items);
    assert_eq!((answer.shown, answer.total), (2, 3));
    assert_eq!(answer.findings.len(), 2);
    assert_eq!(answer.rules[0].shown, 2);
    assert_eq!(answer.rules[0].total, 3);
    assert!(answer.scope.contains("2 of 3 findings listed"));
}

#[test]
fn rules_the_reviewer_found_less_useful_come_after_the_trusted_ones() {
    let mut case = case();
    case.rates.insert("ai-review.naming-clarity".into(), 0.8);
    case.rates.insert("ai-review.correctness".into(), 0.1);
    let answer = run(
        &case,
        &[
            item("naming-clarity", "src/a.rs", 11, "new", "rename it"),
            item("security", "src/a.rs", 12, "new", "no verdicts yet"),
            item("correctness", "src/a.rs", 13, "new", "a bug"),
        ],
    );
    let rules: Vec<_> = answer.findings.iter().map(|f| f.rule.as_str()).collect();
    assert_eq!(
        rules,
        [
            "ai-review.security",
            "ai-review.correctness",
            "ai-review.naming-clarity"
        ]
    );
}

#[test]
fn a_long_message_is_cut_to_300_and_the_label_to_80_with_the_full_text_as_detail() {
    let long = "word ".repeat(100);
    let answer = run(
        &case(),
        &[item("correctness", "src/a.rs", 11, "new", &long)],
    );
    let annotation = &answer.findings[0].annotation;
    assert!(annotation.label.chars().count() <= 80);
    assert!(
        annotation
            .detail
            .as_deref()
            .is_some_and(|d| d.chars().count() <= MESSAGE_CHARS)
    );
}

#[test]
fn control_characters_and_empty_messages_are_handled() {
    let answer = run(
        &case(),
        &[
            item(
                "correctness",
                "src/a.rs",
                11,
                "new",
                "line one\\nline\\u0000two\\u001b[31m",
            ),
            item("correctness", "src/a.rs", 12, "new", "   "),
        ],
    );
    assert_eq!(answer.shown, 1);
    assert_eq!(dropped(&answer).malformed, 1);
    let label = &answer.findings[0].annotation.label;
    assert!(!label.chars().any(char::is_control), "{label:?}");
}

#[test]
fn nothing_found_is_an_answer_that_says_so() {
    let answer = run(&case(), &[]);
    assert_eq!((answer.shown, answer.total), (0, 0));
    assert!(answer.rules.is_empty());
    assert!(answer.scope.contains("0 of 0 findings listed"));
}

#[test]
fn the_scope_says_how_many_files_did_not_fit() {
    let mut case = case();
    case.budget.max_files = 1;
    let answer = run(&case, &[]);
    assert!(
        answer.scope.contains("1 of 4 changed files"),
        "{}",
        answer.scope
    );
}
