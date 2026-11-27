//! How a forge task's work shows on the board. A remote issue has no status of its own in this app:
//! its branch and its pull/merge request say how far the work got.

use super::model::{Task, TaskSource, TaskStatus};

/// Delivery instructions added to the handoff of a GitHub or GitLab task. The agent opens a draft
/// request; the author marks it ready when the work is ready for review.
pub fn delivery_instructions(task: &Task) -> Option<String> {
    if task.source == TaskSource::Local {
        return None;
    }
    let closes = task
        .number
        .map(|number| format!("Closes #{number}"))
        .unwrap_or_else(|| "Reference the issue".to_string());
    Some(format!(
        "Delivery: when the work is committed, push the branch and open a draft pull request \
         (GitHub: `gh pr create --draft`; GitLab: `glab mr create --draft`) into the base branch. \
         Title it with the task title, put `{closes}` in the body, and keep it a draft. \
         Report its URL. Do not mark it ready for review; the author does that when they are done."
    ))
}

/// The board status of a forge issue. An open draft request is in progress, a ready one is in
/// review, and a branch with no request yet is in progress once the issue is still open. Closed
/// issues keep their own state, so a merged request never reopens a task.
pub fn forge_task_status(
    issue: TaskStatus,
    branch_exists: bool,
    open_review_draft: Option<bool>,
) -> TaskStatus {
    if matches!(issue, TaskStatus::Done | TaskStatus::Archived) {
        return issue;
    }
    match open_review_draft {
        Some(true) => TaskStatus::InProgress,
        Some(false) => TaskStatus::InReview,
        None if branch_exists && issue == TaskStatus::Todo => TaskStatus::InProgress,
        None => issue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_request_is_in_progress_and_a_ready_one_is_in_review() {
        assert_eq!(
            forge_task_status(TaskStatus::Todo, true, Some(true)),
            TaskStatus::InProgress
        );
        assert_eq!(
            forge_task_status(TaskStatus::InProgress, true, Some(false)),
            TaskStatus::InReview
        );
    }

    #[test]
    fn a_branch_without_a_request_is_in_progress_only_while_the_issue_is_open() {
        assert_eq!(
            forge_task_status(TaskStatus::Todo, true, None),
            TaskStatus::InProgress
        );
        assert_eq!(
            forge_task_status(TaskStatus::Todo, false, None),
            TaskStatus::Todo
        );
    }

    #[test]
    fn a_closed_issue_keeps_its_state_whatever_the_request() {
        assert_eq!(
            forge_task_status(TaskStatus::Done, true, Some(false)),
            TaskStatus::Done
        );
    }
}
