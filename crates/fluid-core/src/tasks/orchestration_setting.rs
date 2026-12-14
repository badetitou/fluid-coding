//! The `orchestration` setting of a parent task (ADR-0083) and the reason a chain has nothing to
//! start. Pure: no I/O.

use serde::{Deserialize, Serialize};

use super::model::{Task, TaskStatus};
use super::orchestration::ordered_children;

/// How a parent drives its sub-tasks. `Off` is the default and today's behaviour.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Orchestration {
    #[default]
    Off,
    Stacked,
}

impl Orchestration {
    pub fn is_off(&self) -> bool {
        *self == Self::Off
    }

    pub fn frontmatter(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Stacked => "stacked",
        }
    }

    /// Unknown tokens read as `Off`, so a hand-edited file never blocks a load.
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "stacked" => Self::Stacked,
            _ => Self::Off,
        }
    }
}

/// Why a stacked chain has no child to start now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChainIdle {
    /// The parent has no live children.
    NoChildren,
    /// A child is in progress.
    Busy,
    /// Every child is in review or done.
    Finished,
    /// The next child waits for a predecessor that is not in review or done (failed or abandoned).
    Blocked,
}

impl ChainIdle {
    pub fn message(self) -> &'static str {
        match self {
            Self::NoChildren => "The parent has no sub-tasks to start.",
            Self::Busy => "A sub-task is already in progress.",
            Self::Finished => "Every sub-task is in review or done.",
            Self::Blocked => {
                "The chain waits: the previous sub-task is not in review or done. Fix or move it first."
            }
        }
    }
}

/// Explains a `None` from `next_child`.
pub fn chain_idle(children: &[Task], order: &[String]) -> ChainIdle {
    let chain = ordered_children(children, order);
    if chain.is_empty() {
        ChainIdle::NoChildren
    } else if chain.iter().any(|t| t.status == TaskStatus::InProgress) {
        ChainIdle::Busy
    } else if chain.iter().any(|t| t.status == TaskStatus::Todo) {
        ChainIdle::Blocked
    } else {
        ChainIdle::Finished
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(number: u64, status: TaskStatus) -> Task {
        let mut task = Task::local(number, format!("Step {number}"), "t");
        task.status = status;
        task
    }

    #[test]
    fn the_setting_defaults_to_off_and_parses_leniently() {
        let task = Task::local(1, "T", "t");
        assert_eq!(task.orchestration, Orchestration::Off);
        assert_eq!(Orchestration::parse("Stacked"), Orchestration::Stacked);
        assert_eq!(Orchestration::parse("whatever"), Orchestration::Off);
    }

    #[test]
    fn idle_reasons() {
        use TaskStatus::*;
        assert_eq!(chain_idle(&[], &[]), ChainIdle::NoChildren);
        assert_eq!(chain_idle(&[task(1, InProgress)], &[]), ChainIdle::Busy);
        assert_eq!(chain_idle(&[task(1, Done)], &[]), ChainIdle::Finished);
        // A todo child behind a todo-less-but-not-ready predecessor: here the predecessor is archived-free Todo first.
        assert_eq!(
            chain_idle(&[task(1, Archived), task(2, Done)], &[]),
            ChainIdle::Finished
        );
    }
}
