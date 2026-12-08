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
fn a_grounded_finding_is_listed_with_its_rule_and_never_claims_more_than_likely() {
    let answer = run(
        &case(),
        &[item(
            "correctness",
            "src/a.rs",
            11,
            "new",
            "Null is not handled here.",
        )],
    );
    let finding = &answer.findings[0];
    assert_eq!(
        (finding.rule.as_str(), finding.annotation.line),
        ("ai-review.correctness", 11)
    );
    assert_eq!(
        finding.annotation.confidence,
        Confidence::Likely,
        "high is likely, never exact"
    );
    assert_eq!(finding.state, FindingState::Unverified);
    assert_eq!(finding.annotation.source, SOURCE);
    assert!(!finding.annotation.approximate);
    assert_eq!((answer.shown, answer.total), (1, 1));
    assert_eq!(dropped(&answer), FindingsDropped::default());
    assert!(answer.scope.contains("1 of 1 findings listed"));
    assert!(answer.scope.contains("not exhaustive"));
}

#[test]
fn grounding_uses_the_hunks_the_new_side_and_the_old_side_for_removed_lines() {
    let answer = run(
        &case(),
        &[
            item("correctness", "src/a.rs", 12, "new", "inside the hunk"),
            item("correctness", "src/a.rs", 11, "old", "the removed line"),
            item(
                "correctness",
                "src/gone.rs",
                2,
                "old",
                "line of a deleted file",
            ),
            item("correctness", "src/a.rs", 40, "new", "outside any hunk"),
            item(
                "correctness",
                "src/a.rs",
                14,
                "old",
                "old side has no line 14",
            ),
            item(
                "correctness",
                "src/gone.rs",
                1,
                "new",
                "a deleted file has no new side",
            ),
            item("correctness", "src/other.rs", 1, "new", "not in the change"),
            item("correctness", "src/a.rs", 11, "left", "not a side"),
        ],
    );
    assert_eq!(answer.shown, 3);
    assert_eq!(dropped(&answer).ungrounded, 5);
}

#[test]
fn a_renamed_file_grounds_on_its_new_path_and_not_its_old_one() {
    let answer = run(
        &case(),
        &[
            item(
                "tests-missing",
                "new/name.rs",
                2,
                "new",
                "added line of the renamed file",
            ),
            item(
                "tests-missing",
                "old/name.rs",
                2,
                "new",
                "the old path is not in the change",
            ),
            item(
                "tests-missing",
                "./new/name.rs",
                2,
                "new",
                "added line of the renamed file",
            ),
        ],
    );
    assert_eq!((answer.shown, dropped(&answer).ungrounded), (1, 1));
    assert_eq!(
        dropped(&answer).duplicates,
        1,
        "./new/name.rs is the same anchor"
    );
}

#[test]
fn a_rule_outside_the_taxonomy_is_dropped_and_counted() {
    let answer = run(
        &case(),
        &[
            item("style", "src/a.rs", 11, "new", "a nit"),
            item(
                "AI-REVIEW.Security",
                "src/a.rs",
                12,
                "new",
                "prefixed and cased",
            ),
        ],
    );
    assert_eq!(dropped(&answer).unknown_rule, 1);
    assert_eq!(answer.findings[0].rule, "ai-review.security");
}

#[test]
fn the_same_rule_anchor_and_message_is_merged_whatever_its_spelling() {
    let answer = run(
        &case(),
        &[
            item(
                "correctness",
                "src/a.rs",
                11,
                "new",
                "Missing   null check!",
            ),
            item("correctness", "src/a.rs", 11, "new", "missing null check"),
            item("correctness", "src/a.rs", 12, "new", "missing null check"),
            item("security", "src/a.rs", 11, "new", "missing null check"),
        ],
    );
    assert_eq!((answer.shown, dropped(&answer).duplicates), (3, 1));
}

#[test]
fn the_repeat_key_follows_rule_and_message_across_files_and_the_id_follows_the_anchor() {
    let answer = run(
        &case(),
        &[
            item("correctness", "src/a.rs", 11, "new", "Unchecked index."),
            item("correctness", "src/new.rs", 2, "new", "unchecked index"),
            item("security", "src/a.rs", 12, "new", "unchecked index"),
        ],
    );
    let [a, b, c] = [
        &answer.findings[0],
        &answer.findings[1],
        &answer.findings[2],
    ];
    let find = |path: &str, rule: &str| {
        answer
            .findings
            .iter()
            .find(|f| f.annotation.path == path && f.rule == rule)
            .expect("finding")
    };
    let (first, second, third) = (
        find("src/a.rs", "ai-review.correctness"),
        find("src/new.rs", "ai-review.correctness"),
        find("src/a.rs", "ai-review.security"),
    );
    assert_eq!(
        first.repeat_key, second.repeat_key,
        "same problem in two files"
    );
    assert_ne!(
        first.repeat_key, third.repeat_key,
        "another rule is another problem"
    );
    assert_ne!(first.annotation.id, second.annotation.id);
    let ids: BTreeSet<_> = [a, b, c].iter().map(|f| &f.annotation.id).collect();
    assert_eq!(ids.len(), 3);
    let again = run(
        &case(),
        &[item(
            "correctness",
            "src/a.rs",
            11,
            "new",
            "Unchecked index.",
        )],
    );
    assert_eq!(
        again.findings[0].annotation.id, first.annotation.id,
        "stable across runs"
    );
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
