//! Which local branches the branch selector may delete. Pure: git facts are gathered by `fluid-index`
//! and passed in, so the rule can be tested without a repository.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteRefusal {
    /// The base branch (usually `main`) is never deleted from the selector.
    BaseBranch,
    /// The branch is checked out in the main checkout, which is never removed.
    CheckedOutInMain,
}

impl fmt::Display for DeleteRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BaseBranch => write!(formatter, "the base branch cannot be deleted"),
            Self::CheckedOutInMain => write!(formatter, "checked out in the main checkout"),
        }
    }
}

/// The reason `branch` cannot be deleted, or `None` when it can. `checked_out_in_main` is true when
/// the main checkout's HEAD is this branch.
pub fn delete_refusal(
    branch: &str,
    base: &str,
    checked_out_in_main: bool,
) -> Option<DeleteRefusal> {
    if branch == base {
        Some(DeleteRefusal::BaseBranch)
    } else if checked_out_in_main {
        Some(DeleteRefusal::CheckedOutInMain)
    } else {
        None
    }
}

/// Why a closed issue's branch is kept instead of removed (#391). Each reason is shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeepReason {
    /// The branch has commits the base branch does not have.
    NotMerged,
    /// The worktree has this many changed or untracked paths.
    Uncommitted(usize),
    /// The branch can never be deleted from here (the base branch, or checked out in the main checkout).
    Refused(DeleteRefusal),
}

impl fmt::Display for KeepReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotMerged => write!(formatter, "the branch is not merged into the base branch"),
            Self::Uncommitted(count) => {
                write!(formatter, "its worktree has {count} uncommitted change(s)")
            }
            Self::Refused(reason) => write!(formatter, "{reason}"),
        }
    }
}

/// The git facts about an issue's branch that decide its cleanup. `has_worktree` is false when no
/// worktree is attached to the branch: such a branch is out of scope and is left alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueCleanupFacts {
    pub has_worktree: bool,
    pub refusal: Option<DeleteRefusal>,
    pub merged: bool,
    pub uncommitted: usize,
}

/// What the cleanup should do with the branch, decided before anything is removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueCleanupVerdict {
    Nothing,
    Remove,
    Keep(Vec<KeepReason>),
}

/// Removes only a worktree whose branch is merged, whose files are all committed and that the rules
/// allow to delete. Every reason that keeps it is collected, so the user sees them all.
pub fn issue_cleanup_verdict(facts: &IssueCleanupFacts) -> IssueCleanupVerdict {
    if !facts.has_worktree {
        return IssueCleanupVerdict::Nothing;
    }
    let mut reasons = Vec::new();
    if let Some(reason) = facts.refusal {
        reasons.push(KeepReason::Refused(reason));
    }
    if !facts.merged {
        reasons.push(KeepReason::NotMerged);
    }
    if facts.uncommitted > 0 {
        reasons.push(KeepReason::Uncommitted(facts.uncommitted));
    }
    if reasons.is_empty() {
        IssueCleanupVerdict::Remove
    } else {
        IssueCleanupVerdict::Keep(reasons)
    }
}

/// What the cleanup of a closed issue's branch did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueBranchCleanup {
    /// No worktree is attached to the branch, so there was nothing to clean up.
    Nothing,
    /// The worktree and the merged local branch were removed.
    Removed { branch: String },
    /// Both were kept, for the reasons given.
    Kept {
        branch: String,
        reasons: Vec<KeepReason>,
    },
}

#[cfg(test)]
mod tests {
    use super::{
        DeleteRefusal, IssueCleanupFacts, IssueCleanupVerdict, KeepReason, delete_refusal,
        issue_cleanup_verdict,
    };

    #[test]
    fn an_ordinary_branch_can_be_deleted() {
        assert_eq!(delete_refusal("12-fix", "main", false), None);
    }

    #[test]
    fn the_base_branch_is_refused_even_when_not_checked_out() {
        assert_eq!(
            delete_refusal("main", "main", false),
            Some(DeleteRefusal::BaseBranch)
        );
    }

    #[test]
    fn the_branch_checked_out_in_the_main_checkout_is_refused() {
        assert_eq!(
            delete_refusal("spike", "main", true),
            Some(DeleteRefusal::CheckedOutInMain)
        );
    }

    #[test]
    fn the_base_reason_wins_when_both_apply() {
        assert_eq!(
            delete_refusal("main", "main", true),
            Some(DeleteRefusal::BaseBranch)
        );
    }

    fn facts(merged: bool, uncommitted: usize) -> IssueCleanupFacts {
        IssueCleanupFacts {
            has_worktree: true,
            refusal: None,
            merged,
            uncommitted,
        }
    }

    #[test]
    fn a_merged_clean_worktree_is_removed() {
        assert_eq!(
            issue_cleanup_verdict(&facts(true, 0)),
            IssueCleanupVerdict::Remove
        );
    }

    #[test]
    fn an_unmerged_branch_is_kept_with_its_reason() {
        assert_eq!(
            issue_cleanup_verdict(&facts(false, 0)),
            IssueCleanupVerdict::Keep(vec![KeepReason::NotMerged])
        );
    }

    #[test]
    fn a_dirty_worktree_is_kept_with_the_count_of_changes() {
        assert_eq!(
            issue_cleanup_verdict(&facts(true, 3)),
            IssueCleanupVerdict::Keep(vec![KeepReason::Uncommitted(3)])
        );
    }

    #[test]
    fn every_reason_to_keep_is_reported_together() {
        assert_eq!(
            issue_cleanup_verdict(&facts(false, 1)),
            IssueCleanupVerdict::Keep(vec![KeepReason::NotMerged, KeepReason::Uncommitted(1)])
        );
    }

    #[test]
    fn a_branch_with_no_worktree_is_left_alone() {
        let untouched = IssueCleanupFacts {
            has_worktree: false,
            ..facts(true, 0)
        };
        assert_eq!(
            issue_cleanup_verdict(&untouched),
            IssueCleanupVerdict::Nothing
        );
    }

    #[test]
    fn a_refused_branch_is_kept_even_when_merged_and_clean() {
        let refused = IssueCleanupFacts {
            refusal: Some(DeleteRefusal::CheckedOutInMain),
            ..facts(true, 0)
        };
        assert_eq!(
            issue_cleanup_verdict(&refused),
            IssueCleanupVerdict::Keep(vec![KeepReason::Refused(DeleteRefusal::CheckedOutInMain)])
        );
    }
}
