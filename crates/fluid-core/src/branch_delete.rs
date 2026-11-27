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

#[cfg(test)]
mod tests {
    use super::{DeleteRefusal, delete_refusal};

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
}
