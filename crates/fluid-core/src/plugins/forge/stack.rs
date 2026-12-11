//! Stacked requests: when the request below a stack merges, the open requests built on its branch
//! move to the branch it was merged into (ADR-0083). Pure: the caller does the forge calls.

use super::{ForgeReviewState, ForgeReviewSummary, review_number};

/// The open requests to retarget after `merged` landed: those whose base is the merged request's
/// source branch. Each moves to `merged.target_branch` (main for the first request of a stack).
/// Returns `(number, new base)` pairs, in review-id order; the merged request itself is skipped.
pub fn stacked_retargets(
    merged: &ForgeReviewSummary,
    open: &[ForgeReviewSummary],
) -> Vec<(u64, String)> {
    let mut moves: Vec<(u64, String)> = open
        .iter()
        .filter(|review| {
            review.state == ForgeReviewState::Open
                && review.id != merged.id
                && !merged.source_branch.is_empty()
                && review.target_branch == merged.source_branch
        })
        .filter_map(|review| Some((review_number(&review.id)?, merged.target_branch.clone())))
        .collect();
    moves.sort();
    moves
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ForgeKind;

    fn review(id: &str, source: &str, target: &str) -> ForgeReviewSummary {
        ForgeReviewSummary {
            id: id.into(),
            account_id: "a".into(),
            kind: ForgeKind::GitHub,
            title: "t".into(),
            author: "x".into(),
            state: ForgeReviewState::Open,
            source_branch: source.into(),
            target_branch: target.into(),
            draft: true,
            url: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn the_request_built_on_the_merged_branch_moves_to_its_target() {
        let merged = review("github:o/r#1", "1-first", "main");
        let open = [
            merged.clone(),
            review("github:o/r#2", "2-second", "1-first"),
            review("github:o/r#3", "3-other", "main"),
        ];
        assert_eq!(stacked_retargets(&merged, &open), vec![(2, "main".into())]);
    }

    #[test]
    fn a_middle_request_hands_its_child_to_its_own_base() {
        let merged = review("github:o/r#2", "2-second", "1-first");
        let open = [review("github:o/r#3", "3-third", "2-second")];
        assert_eq!(
            stacked_retargets(&merged, &open),
            vec![(3, "1-first".into())]
        );
    }

    #[test]
    fn nothing_moves_without_a_stacked_request() {
        let merged = review("github:o/r#1", "1-first", "main");
        assert!(stacked_retargets(&merged, std::slice::from_ref(&merged)).is_empty());
    }
}
