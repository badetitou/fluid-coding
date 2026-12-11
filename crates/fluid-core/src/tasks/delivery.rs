//! How a forge task's work shows on the board. A remote issue has no status of its own in this app:
//! its branch and its pull/merge request say how far the work got.

use super::model::{Task, TaskSource, TaskStatus};

/// Delivery instructions added to the handoff of a GitHub or GitLab task. The agent opens a draft
/// request; the author marks it ready when the work is ready for review.
pub fn delivery_instructions(task: &Task) -> Option<String> {
    delivery_instructions_for(task, None)
}

/// Same, for a stacked child: `base` is its predecessor's branch, the one the request targets.
pub fn delivery_instructions_for(task: &Task, base: Option<&str>) -> Option<String> {
    if task.source == TaskSource::Local {
        return None;
    }
    let closes = task
        .number
        .map(|number| format!("Closes #{number}"))
        .unwrap_or_else(|| "Reference the issue".to_string());
    let target = match base {
        Some(base) => format!(
            "into `{base}` (the predecessor's branch you were given; pass `--base {base}`, never main)"
        ),
        None => "into the base branch".to_string(),
    };
    Some(format!(
        "Delivery: as soon as the first step is committed, push the task branch and open a draft \
         pull request (GitHub: `gh pr create --draft`; GitLab: `glab mr create --draft`) {target}. Title it with the task title and put `{closes}` in the body. Then work step by step: \
         commit each step on the task branch and push after each commit. When every check passes and \
         the work is finished, mark the request ready for review (GitHub: `gh pr ready`; GitLab: \
         `glab mr update --ready`). Report its URL. Never force-push and never push to the base branch."
    ))
}

/// A forge task has no file of its own to remember its branch, so a refresh of the issue drops it.
/// Once that branch exists in the local checkout the work has started here: keep it on the task,
/// which is what offers Review on the card and lets the decision bar push the branch (#206). A task
/// whose work has not started locally keeps no branch.
pub fn attach_worktree_branch(task: &mut Task, local_branches: &[String]) {
    let branch = task
        .branch
        .clone()
        .unwrap_or_else(|| super::providers::branch_name(task));
    if local_branches.contains(&branch) {
        task.branch = Some(branch);
    }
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

    fn forge_task(branch: Option<&str>) -> Task {
        serde_json::from_value(serde_json::json!({
            "key": "github:o/r#7",
            "source": "github",
            "number": 7,
            "title": "Fix login",
            "branch": branch,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        }))
        .expect("task")
    }

    #[test]
    fn the_default_delivery_text_targets_the_base_branch() {
        let text = delivery_instructions(&forge_task(None)).expect("text");
        assert!(text.contains(") into the base branch. Title"));
        assert!(!text.contains("--base"));
        assert_eq!(
            delivery_instructions_for(&forge_task(None), None),
            Some(text)
        );
    }

    #[test]
    fn a_stacked_child_opens_its_request_into_the_predecessor_branch() {
        let text = delivery_instructions_for(&forge_task(None), Some("6-first")).expect("text");
        assert!(text.contains("into `6-first`"));
        assert!(text.contains("--base 6-first"));
    }

    #[test]
    fn a_forge_task_gets_its_branch_back_once_the_worktree_exists() {
        let mut task = forge_task(None);
        assert_eq!(task.branch, None);
        attach_worktree_branch(&mut task, &["other".to_string()]);
        assert_eq!(task.branch, None);
        attach_worktree_branch(&mut task, &["7-fix-login".to_string()]);
        assert_eq!(task.branch.as_deref(), Some("7-fix-login"));
    }

    #[test]
    fn a_recorded_branch_is_kept_even_when_it_is_not_listed() {
        let mut task = forge_task(Some("7-fix-login"));
        attach_worktree_branch(&mut task, &[]);
        assert_eq!(task.branch.as_deref(), Some("7-fix-login"));
    }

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
