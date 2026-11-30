use std::collections::BTreeMap;

use super::{NestingIndex, Task, TaskQuery, TaskSource, TaskStatus, model::default_limit};

impl Default for TaskQuery {
    fn default() -> Self {
        Self {
            statuses: Vec::new(),
            source: None,
            labels: Vec::new(),
            milestone: None,
            parent: None,
            search: None,
            limit: default_limit(),
            offset: 0,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TaskStore {
    by_key: BTreeMap<String, Task>,
}

impl TaskStore {
    pub fn from_tasks(tasks: impl IntoIterator<Item = Task>) -> Self {
        let mut store = Self::default();
        for task in tasks {
            store.upsert(task);
        }
        store.link_children();
        store
    }

    /// Fills each parent's `children` from the children's `parent` keys. Idempotent: files only
    /// store `parent`, so every load path (startup, reload, project switch) calls this.
    pub fn link_children(&mut self) {
        let links = self
            .by_key
            .values()
            .filter_map(|task| task.parent.clone().map(|parent| (parent, task.key.clone())))
            .collect::<Vec<_>>();
        for (parent, child) in links {
            if let Some(parent) = self.by_key.get_mut(&parent) {
                if !parent.children.contains(&child) {
                    parent.children.push(child);
                }
            }
        }
    }

    pub fn upsert(&mut self, task: Task) -> Option<Task> {
        self.by_key.insert(task.key.clone(), task)
    }

    /// Replaces one provider's snapshot atomically, removing issues closed or hidden remotely.
    pub fn replace_source(&mut self, source: TaskSource, tasks: impl IntoIterator<Item = Task>) {
        self.by_key.retain(|_, task| task.source != source);
        for task in tasks {
            self.upsert(task);
        }
        self.link_children();
    }

    pub fn get(&self, key: &str) -> Option<&Task> {
        self.by_key.get(key)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Task> {
        self.by_key.get_mut(key)
    }

    pub fn values(&self) -> impl Iterator<Item = &Task> {
        self.by_key.values()
    }

    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    pub fn next_local_number(&self) -> u64 {
        self.values()
            .filter(|task| task.source == TaskSource::Local)
            .filter_map(|task| task.number)
            .max()
            .unwrap_or(0)
            + 1
    }

    pub fn children_of(&self, key: &str) -> Vec<&Task> {
        self.values()
            .filter(|task| task.parent.as_deref() == Some(key))
            .collect()
    }

    pub fn list(&self, query: &TaskQuery) -> Vec<Task> {
        let search = query
            .search
            .as_ref()
            .map(|value| value.to_ascii_lowercase());
        let mut tasks =
            self.values()
                .filter(|task| {
                    // Archived tasks only appear when a query names the status explicitly.
                    if query.statuses.is_empty() {
                        task.status != TaskStatus::Archived
                    } else {
                        query.statuses.contains(&task.status)
                    }
                })
                .filter(|task| query.source.is_none_or(|source| task.source == source))
                .filter(|task| {
                    query.labels.is_empty()
                        || query.labels.iter().any(|label| task.labels.contains(label))
                })
                .filter(|task| {
                    query.milestone.as_ref().is_none_or(|milestone| {
                        task.milestone.as_deref() == Some(milestone.as_str())
                    })
                })
                .filter(|task| match query.parent.as_deref() {
                    None => true,
                    Some("root") => task.parent.is_none(),
                    Some(parent) => task.parent.as_deref() == Some(parent),
                })
                .filter(|task| match &search {
                    None => true,
                    Some(needle) => {
                        task.title.to_ascii_lowercase().contains(needle)
                            || task.body.to_ascii_lowercase().contains(needle)
                    }
                })
                .cloned()
                .collect::<Vec<_>>();
        tasks.sort_by(|a, b| {
            a.status
                .rank()
                .cmp(&b.status.rank())
                .then_with(|| a.number.cmp(&b.number))
                .then_with(|| a.key.cmp(&b.key))
        });
        let index = NestingIndex::build(self.values());
        tasks
            .into_iter()
            .skip(query.offset)
            .take(query.limit)
            .map(|mut task| {
                index.apply(&mut task);
                task
            })
            .collect()
    }

    /// One task with its derived sub-task fields, as the API returns it.
    pub fn get_nested(&self, key: &str) -> Option<Task> {
        let mut task = self.get(key).cloned()?;
        NestingIndex::build(self.values()).apply(&mut task);
        Some(task)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::{TaskPatch, providers::local_key};

    fn task(number: u64, status: TaskStatus, labels: &[&str]) -> Task {
        let mut task = Task::local(number, format!("Task {number}"), "2026-11-25T10:00:00Z");
        task.status = status;
        task.labels = labels.iter().map(|label| label.to_string()).collect();
        task
    }

    #[test]
    fn store_filters_by_status_label_and_parent() {
        let mut first = task(1, TaskStatus::Todo, &["core"]);
        let mut child = task(2, TaskStatus::InProgress, &["core"]);
        child.parent = Some(local_key(1));
        let store =
            TaskStore::from_tasks([first.clone(), child.clone(), task(3, TaskStatus::Done, &[])]);

        let query = TaskQuery {
            labels: vec!["core".into()],
            ..TaskQuery::default()
        };
        assert_eq!(store.list(&query).len(), 2);

        let roots = TaskQuery {
            parent: Some("root".into()),
            ..TaskQuery::default()
        };
        assert_eq!(store.list(&roots).len(), 2);

        first.apply(
            &TaskPatch {
                status: Some(TaskStatus::InReview),
                ..TaskPatch::default()
            },
            "2026-11-26T10:00:00Z",
        );
        assert_eq!(first.status, TaskStatus::InReview);
        assert_eq!(first.updated_at, "2026-11-26T10:00:00Z");
        assert_eq!(
            store.get("local:1").map(|t| t.children.clone()),
            Some(vec![local_key(2)])
        );
    }

    #[test]
    fn archived_tasks_are_hidden_unless_the_query_asks_for_them() {
        let store = TaskStore::from_tasks([
            task(1, TaskStatus::Todo, &[]),
            task(2, TaskStatus::Archived, &[]),
        ]);
        let keys = |query: &TaskQuery| {
            store
                .list(query)
                .into_iter()
                .map(|task| task.key)
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&TaskQuery::default()), vec![local_key(1)]);
        let archived = TaskQuery {
            statuses: vec![TaskStatus::Archived],
            ..TaskQuery::default()
        };
        assert_eq!(keys(&archived), vec![local_key(2)]);
    }
}
