use super::*;
use crate::{
    ReviewStateFile, ReviewTotals,
    ai_review::test_support::{added, files, modified},
};

fn budget(max_files: u32, max_diff_bytes: u32) -> AiReviewBudget {
    AiReviewBudget {
        max_files,
        max_diff_bytes,
        ..AiReviewBudget::default()
    }
}

fn review(marks: &[(&str, ReviewStatus)]) -> ReviewState {
    ReviewState {
        revision: 1,
        totals: ReviewTotals::default(),
        files: marks
            .iter()
            .map(|(path, status)| ReviewStateFile {
                path: (*path).into(),
                status: *status,
            })
            .collect(),
    }
}

#[test]
fn lines_carry_the_number_the_answer_must_use() {
    let text = render_file(&files(&[modified("src/a.rs")])[0]);
    assert!(text.starts_with("=== src/a.rs (modified) ===\n@@ -10,3 +10,4 @@"));
    assert!(text.contains("\n 10: keep\n-11: old\n+11: new one\n+12: new two\n 13: tail\n"));
}

#[test]
fn an_empty_change_is_no_changes() {
    assert_eq!(
        select_diff(&[], None, &AiReviewBudget::default()),
        Err(AiReviewError::NoChanges)
    );
}

#[test]
fn unviewed_files_come_before_viewed_ones_then_smaller_before_larger() {
    let all = files(&[
        added("big.rs", 30),
        modified("seen.rs"),
        added("small.rs", 2),
        modified("skimmed.rs"),
    ]);
    let state = review(&[
        ("seen.rs", ReviewStatus::Viewed),
        ("skimmed.rs", ReviewStatus::Skimmed),
    ]);
    let selection = select_diff(&all, Some(&state), &AiReviewBudget::default()).expect("selection");
    assert_eq!(
        selection.sent_paths,
        ["small.rs", "big.rs", "skimmed.rs", "seen.rs"]
    );
    assert_eq!(selection.readable_files, 4);
}

#[test]
fn the_file_cap_leaves_the_lowest_ranked_files_out() {
    let all = files(&[added("a.rs", 1), added("b.rs", 2), added("c.rs", 3)]);
    let selection = select_diff(&all, None, &budget(2, 100_000)).expect("selection");
    assert_eq!(selection.sent_paths, ["a.rs", "b.rs"]);
    assert_eq!((selection.sent_files, selection.readable_files), (2, 3));
}

#[test]
fn the_byte_cap_skips_a_file_that_does_not_fit_and_keeps_smaller_ones() {
    let all = files(&[added("a.rs", 1), added("huge.rs", 500), added("b.rs", 2)]);
    let selection = select_diff(&all, None, &budget(10, 1024)).expect("selection");
    assert_eq!(selection.sent_paths, ["a.rs", "b.rs"]);
    assert!(selection.text.len() <= 1024);
}

#[test]
fn a_change_whose_smallest_file_exceeds_the_budget_is_budget_exceeded() {
    let all = files(&[added("huge.rs", 500)]);
    let error = select_diff(&all, None, &budget(10, 1024)).expect_err("too big");
    assert_eq!(error.code(), "budget_exceeded");
    assert!(error.message().contains("maxDiffBytes"));
}

#[test]
fn a_rename_without_edits_has_nothing_to_read() {
    let all = files(&[
        "diff --git a/x.rs b/y.rs\nsimilarity index 100%\nrename from x.rs\nrename to y.rs\n"
            .to_string(),
    ]);
    assert_eq!(
        select_diff(&all, None, &AiReviewBudget::default()),
        Err(AiReviewError::NoChanges)
    );
}
