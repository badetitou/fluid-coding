//! Sub-task nesting for the board and the task panel (#150). Pure: derived from the `parent` links
//! of a set of tasks, so local tasks and forge sub-issues share one shape. React only renders it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::model::{Task, TaskStatus};

/// At most this many children are listed on a parent; `child_counts.total` stays the real count.
pub const MAX_LISTED_CHILDREN: usize = 50;

/// One sub-task as its parent lists it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskChild {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
    pub title: String,
    pub status: TaskStatus,
}

/// Progress of a parent. Archived children are not counted; `in_progress` includes `in_review`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChildCounts {
    pub total: usize,
    pub done: usize,
    pub in_progress: usize,
}

/// The derived fields of a task in an API response. Never stored: `NestingIndex::apply` fills them.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskNesting {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub child_items: Vec<TaskChild>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_counts: Option<ChildCounts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_status: Option<TaskStatus>,
}

/// Parent/child lookup built once per response, so decorating N tasks stays linear.
#[derive(Debug, Default)]
pub struct NestingIndex {
    children: BTreeMap<String, Vec<TaskChild>>,
    heads: BTreeMap<String, (String, TaskStatus)>,
}

impl NestingIndex {
    pub fn build<'a>(tasks: impl IntoIterator<Item = &'a Task>) -> Self {
        let mut index = Self::default();
        for task in tasks {
            index
                .heads
                .insert(task.key.clone(), (task.title.clone(), task.status));
            if let Some(parent) = &task.parent {
                index
                    .children
                    .entry(parent.clone())
                    .or_default()
                    .push(TaskChild {
                        key: task.key.clone(),
                        number: task.number,
                        title: task.title.clone(),
                        status: task.status,
                    });
            }
        }
        for list in index.children.values_mut() {
            list.retain(|child| child.status != TaskStatus::Archived);
            list.sort_by(|a, b| a.number.cmp(&b.number).then_with(|| a.key.cmp(&b.key)));
        }
        index
    }

    pub fn counts(&self, key: &str) -> Option<ChildCounts> {
        let list = self.children.get(key).filter(|list| !list.is_empty())?;
        let count =
            |wanted: &[TaskStatus]| list.iter().filter(|c| wanted.contains(&c.status)).count();
        Some(ChildCounts {
            total: list.len(),
            done: count(&[TaskStatus::Done]),
            in_progress: count(&[TaskStatus::InProgress, TaskStatus::InReview]),
        })
    }

    /// The nesting of one task: its children when it is a parent, its parent's title and status
    /// when the parent is known (an unknown parent leaves both unset: the chip shows the key).
    pub fn nesting(&self, task: &Task) -> TaskNesting {
        let mut child_items = self.children.get(&task.key).cloned().unwrap_or_default();
        child_items.truncate(MAX_LISTED_CHILDREN);
        let head = task.parent.as_ref().and_then(|key| self.heads.get(key));
        TaskNesting {
            child_items,
            child_counts: self.counts(&task.key),
            parent_title: head.map(|(title, _)| title.clone()),
            parent_status: head.map(|(_, status)| *status),
        }
    }

    pub fn apply(&self, task: &mut Task) {
        task.nesting = self.nesting(task);
    }
}

#[cfg(test)]
#[path = "nesting_tests.rs"]
mod tests;
