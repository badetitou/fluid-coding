//! What dropping a card on a board column does (#98). The web client only names the column; the
//! action it runs is decided here, so a status change on the board is never only cosmetic.

use super::model::{Task, TaskSource, TaskStatus};

/// The columns that run an action when a card is dropped on them. `todo` is not a drop target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropColumn {
    Doing,
    Review,
    Done,
}

impl DropColumn {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "doing" => Some(Self::Doing),
            "review" => Some(Self::Review),
            "done" => Some(Self::Done),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Doing => "doing",
            Self::Review => "review",
            Self::Done => "done",
        }
    }
}

/// The work a drop performs. `None` is a drop that changes nothing: the card is already there, or
/// the review is automatic (a task without a worktree has nothing for the user to inspect).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropAction {
    None,
    /// Start work on the task, with the existing start flow.
    Start,
    /// Move the user into the task's worktree on this branch.
    OpenWorktree {
        branch: String,
    },
    /// Merge the task's open pull/merge request(s) and close the task.
    Merge,
}

/// Decides the action for dropping `task` on `column`. A refusal carries the reason shown to the user.
pub fn drop_action(task: &Task, column: DropColumn) -> Result<DropAction, String> {
    match column {
        DropColumn::Doing => match task.status {
            TaskStatus::InProgress => Ok(DropAction::None),
            TaskStatus::Done => Err("A done task cannot be started again.".to_string()),
            TaskStatus::Archived => Err("Restore the task before starting it.".to_string()),
            TaskStatus::Todo | TaskStatus::InReview => Ok(DropAction::Start),
        },
        DropColumn::Review => match (&task.branch, task.status) {
            // Automatic review: no worktree, so nothing to open.
            (None, _) => Ok(DropAction::None),
            (Some(_), TaskStatus::Archived) => {
                Err("Restore the task before reviewing it.".to_string())
            }
            (Some(branch), _) => Ok(DropAction::OpenWorktree {
                branch: branch.clone(),
            }),
        },
        DropColumn::Done => match task.status {
            TaskStatus::Done => Ok(DropAction::None),
            TaskStatus::Archived => Err("Restore the task before merging it.".to_string()),
            // A local task merges its branch only once its agent work is in review; a forge task
            // merges its open pull/merge request whatever its state on the board.
            _ if task.source == TaskSource::Local && task.status != TaskStatus::InReview => {
                Err("Only tasks in review can be merged.".to_string())
            }
            _ => Ok(DropAction::Merge),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(source: TaskSource, status: TaskStatus, branch: Option<&str>) -> Task {
        let mut task = Task::local(7, "A task", "2026-11-27T10:00:00Z");
        task.source = source;
        task.status = status;
        task.branch = branch.map(str::to_string);
        if source != TaskSource::Local {
            task.key = "github:owner/repo#7".to_string();
        }
        task
    }

    #[test]
    fn column_names_parse_only_the_three_action_columns() {
        assert_eq!(DropColumn::parse("doing"), Some(DropColumn::Doing));
        assert_eq!(DropColumn::parse("review"), Some(DropColumn::Review));
        assert_eq!(DropColumn::parse("done"), Some(DropColumn::Done));
        assert_eq!(DropColumn::parse("todo"), None);
        assert_eq!(DropColumn::parse("in_progress"), None);
    }

    #[test]
    fn dropping_on_doing_starts_work_unless_it_is_already_running_or_closed() {
        let todo = task(TaskSource::Local, TaskStatus::Todo, None);
        assert_eq!(drop_action(&todo, DropColumn::Doing), Ok(DropAction::Start));
        let running = task(TaskSource::Local, TaskStatus::InProgress, Some("7-a"));
        assert_eq!(
            drop_action(&running, DropColumn::Doing),
            Ok(DropAction::None)
        );
        let done = task(TaskSource::Local, TaskStatus::Done, Some("7-a"));
        assert!(drop_action(&done, DropColumn::Doing).is_err());
        let archived = task(TaskSource::Local, TaskStatus::Archived, None);
        assert!(drop_action(&archived, DropColumn::Doing).is_err());
    }

    #[test]
    fn dropping_on_review_opens_the_worktree_and_does_nothing_when_automatic() {
        let with_branch = task(TaskSource::Local, TaskStatus::InReview, Some("7-a"));
        assert_eq!(
            drop_action(&with_branch, DropColumn::Review),
            Ok(DropAction::OpenWorktree {
                branch: "7-a".to_string()
            })
        );
        let without_branch = task(TaskSource::Local, TaskStatus::Todo, None);
        assert_eq!(
            drop_action(&without_branch, DropColumn::Review),
            Ok(DropAction::None)
        );
        let archived = task(TaskSource::Local, TaskStatus::Archived, Some("7-a"));
        assert!(drop_action(&archived, DropColumn::Review).is_err());
    }

    #[test]
    fn dropping_on_done_merges_and_only_local_tasks_must_be_in_review_first() {
        let in_review = task(TaskSource::Local, TaskStatus::InReview, Some("7-a"));
        assert_eq!(
            drop_action(&in_review, DropColumn::Done),
            Ok(DropAction::Merge)
        );
        let running = task(TaskSource::Local, TaskStatus::InProgress, Some("7-a"));
        assert!(drop_action(&running, DropColumn::Done).is_err());
        let forge = task(TaskSource::Github, TaskStatus::InProgress, Some("7-a"));
        assert_eq!(drop_action(&forge, DropColumn::Done), Ok(DropAction::Merge));
        let done = task(TaskSource::Local, TaskStatus::Done, None);
        assert_eq!(drop_action(&done, DropColumn::Done), Ok(DropAction::None));
    }
}
