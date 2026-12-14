//! Input contracts for creating and updating a task. Pure: no I/O, no runtime.

use serde::{Deserialize, Serialize};

use super::model::{TaskSource, TaskStatus};

/// Where a new issue should be written. `Auto` lets the server pick the connected forge of the
/// active repository, falling back to the local kanban when none is connected.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskDraftSource {
    #[default]
    Auto,
    Local,
    Github,
    Gitlab,
}

impl TaskDraftSource {
    /// `None` means the server resolves the target from the active repository.
    pub fn source(self) -> Option<TaskSource> {
        match self {
            Self::Auto => None,
            Self::Local => Some(TaskSource::Local),
            Self::Github => Some(TaskSource::Github),
            Self::Gitlab => Some(TaskSource::Gitlab),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskDraft {
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub source: TaskDraftSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<TaskStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Set or clear the autowork queue flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autowork: Option<bool>,
    /// Set the parent orchestration (`off` or `stacked`, ADR-0083).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orchestration: Option<super::orchestration_setting::Orchestration>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_source_defaults_to_auto_and_keeps_explicit_targets() {
        let draft: TaskDraft = serde_json::from_str(r#"{"title":"A task"}"#).expect("draft");
        assert_eq!(draft.source, TaskDraftSource::Auto);
        assert_eq!(draft.source.source(), None);
        let explicit: TaskDraft =
            serde_json::from_str(r#"{"title":"A task","source":"gitlab"}"#).expect("draft");
        assert_eq!(explicit.source.source(), Some(TaskSource::Gitlab));
        assert_eq!(
            serde_json::to_string(&TaskDraftSource::Auto).expect("source"),
            "\"auto\""
        );
    }
}

/// A problem found while reading local issue files, surfaced by `GET /api/tasks/warnings`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TaskWarning {
    /// Repo-relative path of the offending file, e.g. `.claude/issues/1-demo-videos.md`.
    pub path: String,
    pub message: String,
}

#[cfg(test)]
mod warning_tests {
    use super::TaskWarning;

    #[test]
    fn task_warnings_match_the_shared_fixture() {
        let fixture = include_str!("../../../../fixtures/contracts/task-warnings.json");
        let warnings: Vec<TaskWarning> = serde_json::from_str(fixture).expect("fixture");
        assert_eq!(warnings.len(), 2);
        assert_eq!(warnings[0].path, ".claude/issues/1-demo-videos.md");
        let round: serde_json::Value = serde_json::to_value(&warnings).expect("serialize");
        assert_eq!(
            round,
            serde_json::from_str::<serde_json::Value>(fixture).expect("json")
        );
    }
}
