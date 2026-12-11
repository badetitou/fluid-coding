use serde::{Deserialize, Serialize};

use super::draft::TaskPatch;

/// Task model shared by the local Markdown board, GitHub issues/Projects and GitLab work items/boards.
/// The four statuses come from the badetitou-team flow.

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TaskSource {
    #[default]
    Local,
    Github,
    Gitlab,
}

impl TaskSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Github => "github",
            Self::Gitlab => "gitlab",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "local" => Some(Self::Local),
            "github" | "gh" => Some(Self::Github),
            "gitlab" | "gl" => Some(Self::Gitlab),
            _ => None,
        }
    }
}

#[derive(
    Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    #[default]
    Todo,
    InProgress,
    InReview,
    Done,
    /// Soft-deleted local task: hidden from the board unless asked for, restorable.
    Archived,
}

impl TaskStatus {
    pub fn rank(self) -> u8 {
        match self {
            Self::Todo => 0,
            Self::InProgress => 1,
            Self::InReview => 2,
            Self::Done => 3,
            Self::Archived => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Todo => "Todo",
            Self::InProgress => "In Progress",
            Self::InReview => "In Review",
            Self::Done => "Done",
            Self::Archived => "Archived",
        }
    }

    pub fn frontmatter(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in-progress",
            Self::InReview => "in-review",
            Self::Done => "done",
            Self::Archived => "archived",
        }
    }

    /// GitLab board lists are label-driven in the team flow; Open and Closed are implicit columns.
    pub fn gitlab_label(self) -> Option<&'static str> {
        match self {
            Self::InProgress => Some("workflow::in progress"),
            Self::InReview => Some("workflow::in review"),
            Self::Todo | Self::Done | Self::Archived => None,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "todo" => Some(Self::Todo),
            "in-progress" | "inprogress" | "in progress" => Some(Self::InProgress),
            "in-review" | "inreview" | "in review" => Some(Self::InReview),
            "done" | "closed" => Some(Self::Done),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskLinks {
    #[serde(default)]
    pub changes: Vec<String>,
    #[serde(default)]
    pub pull_requests: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    #[serde(default = "default_version")]
    pub version: u32,
    /// `local:12`, `github:owner/repo#12` or `gitlab:host/group/project#3`.
    pub key: String,
    pub source: TaskSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub status: TaskStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default)]
    pub children: Vec<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub assignees: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_key: Option<String>,
    /// When true, the global autowork queue may start this task automatically (workflow step 4.2).
    #[serde(default)]
    pub autowork: bool,
    /// How this parent drives its sub-tasks (ADR-0083). A missing field means `off`.
    #[serde(
        default,
        skip_serializing_if = "super::orchestration_setting::Orchestration::is_off"
    )]
    pub orchestration: super::orchestration_setting::Orchestration,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub links: TaskLinks,
    /// Derived sub-task fields of an API response (#150); never stored.
    #[serde(flatten)]
    pub nesting: super::nesting::TaskNesting,
}

fn default_version() -> u32 {
    1
}

impl Task {
    pub fn local(number: u64, title: impl Into<String>, now: &str) -> Self {
        Self {
            version: 1,
            key: crate::tasks::providers::local_key(number),
            source: TaskSource::Local,
            number: Some(number),
            title: title.into(),
            body: String::new(),
            status: TaskStatus::Todo,
            parent: None,
            children: Vec::new(),
            labels: Vec::new(),
            assignees: Vec::new(),
            milestone: None,
            branch: None,
            remote_url: None,
            remote_key: None,
            autowork: false,
            orchestration: Default::default(),
            created_at: now.to_string(),
            updated_at: now.to_string(),
            links: TaskLinks::default(),
            nesting: Default::default(),
        }
    }

    pub fn short_id(&self) -> String {
        self.number
            .map(|number| format!("#{number}"))
            .unwrap_or_else(|| self.key.clone())
    }

    pub fn apply(&mut self, patch: &TaskPatch, now: &str) {
        if let Some(title) = &patch.title {
            self.title = title.clone();
        }
        if let Some(body) = &patch.body {
            self.body = body.clone();
        }
        if let Some(status) = patch.status {
            self.status = status;
        }
        if let Some(labels) = &patch.labels {
            self.labels = labels.clone();
        }
        if let Some(milestone) = &patch.milestone {
            self.milestone = Some(milestone.clone());
        }
        if let Some(branch) = &patch.branch {
            self.branch = Some(branch.clone());
        }
        if let Some(autowork) = patch.autowork {
            self.autowork = autowork;
        }
        if let Some(orchestration) = patch.orchestration {
            self.orchestration = orchestration;
        }
        self.updated_at = now.to_string();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskQuery {
    #[serde(default)]
    pub statuses: Vec<TaskStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<TaskSource>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
    /// Use `"root"` for top-level tasks, or a task key for its children.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default)]
    pub offset: usize,
}

pub(crate) fn default_limit() -> usize {
    200
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_mapping_matches_the_team_flow() {
        assert_eq!(
            TaskStatus::parse("in-progress"),
            Some(TaskStatus::InProgress)
        );
        assert_eq!(TaskSource::parse("github"), Some(TaskSource::Github));
        assert_eq!(TaskSource::parse("gh"), Some(TaskSource::Github));
        assert_eq!(TaskSource::parse("nope"), None);
        assert_eq!(TaskStatus::InProgress.frontmatter(), "in-progress");
        assert_eq!(TaskStatus::InProgress.label(), "In Progress");
        assert_eq!(
            TaskStatus::InReview.gitlab_label(),
            Some("workflow::in review")
        );
        assert_eq!(TaskStatus::Done.gitlab_label(), None);
        assert_eq!(TaskStatus::parse("archived"), Some(TaskStatus::Archived));
        assert_eq!(TaskStatus::Archived.frontmatter(), "archived");
        assert_eq!(TaskStatus::Archived.gitlab_label(), None);
        assert_eq!(
            serde_json::to_string(&TaskStatus::Archived).unwrap(),
            "\"archived\""
        );
    }

    #[test]
    fn autowork_flag_defaults_false_and_patches() {
        let mut task = Task::local(1, "T", "2026-01-01T00:00:00Z");
        assert!(!task.autowork);
        task.apply(
            &TaskPatch {
                autowork: Some(true),
                ..TaskPatch::default()
            },
            "2026-01-02T00:00:00Z",
        );
        assert!(task.autowork);
        task.apply(
            &TaskPatch {
                autowork: Some(false),
                ..TaskPatch::default()
            },
            "2026-01-03T00:00:00Z",
        );
        assert!(!task.autowork);
    }
}
