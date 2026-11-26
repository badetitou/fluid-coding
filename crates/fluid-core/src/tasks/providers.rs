use serde::{Deserialize, Serialize};

use super::Task;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskProviderKind {
    Local,
    Github,
    Gitlab,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskCapabilities {
    #[serde(default)]
    pub read: bool,
    #[serde(default)]
    pub create: bool,
    #[serde(default)]
    pub update: bool,
    #[serde(default)]
    pub move_status: bool,
    #[serde(default)]
    pub sub_tasks: bool,
    #[serde(default)]
    pub board: bool,
    #[serde(default)]
    pub milestone: bool,
    #[serde(default)]
    pub pull_requests: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskProviderManifest {
    pub id: String,
    pub label: String,
    pub kind: TaskProviderKind,
    pub capabilities: TaskCapabilities,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<serde_json::Value>,
}

pub fn local_key(number: u64) -> String {
    format!("local:{number}")
}

pub fn github_key(repo: &str, number: u64) -> String {
    format!("github:{repo}#{number}")
}

pub fn gitlab_key(project: &str, iid: u64) -> String {
    format!("gitlab:{project}#{iid}")
}

/// Task title slug as in `board.py` (`slug(title)[:40]`): lowercase ASCII words joined by `-`,
/// at most 40 characters, `task` when nothing usable remains (empty or non-ASCII titles).
pub fn task_slug(title: &str) -> String {
    if !title.chars().any(|ch| ch.is_ascii_alphanumeric()) {
        return "task".into();
    }
    let slug = crate::tags::slugify(title);
    let cut = slug.chars().take(40).collect::<String>();
    cut.trim_end_matches('-').to_string()
}

pub fn branch_name(task: &Task) -> String {
    let number = task.number.unwrap_or(0);
    format!("{number}-{}", task_slug(&task.title))
}

pub fn commit_footer(task: &Task) -> String {
    format!("Refs #{}", task.number.unwrap_or(0))
}

/// Providers advertised to the shell. The local board is always available; GitHub and GitLab are
/// configured by the workspace and can be read-only until credentials are wired.
pub fn provider_manifests() -> Vec<TaskProviderManifest> {
    vec![
        TaskProviderManifest {
            id: "local".into(),
            label: "Local board".into(),
            kind: TaskProviderKind::Local,
            capabilities: TaskCapabilities {
                read: true,
                create: true,
                update: true,
                move_status: true,
                sub_tasks: true,
                board: true,
                milestone: true,
                pull_requests: false,
            },
            config: None,
        },
        TaskProviderManifest {
            id: "github".into(),
            label: "GitHub".into(),
            kind: TaskProviderKind::Github,
            capabilities: TaskCapabilities {
                read: true,
                create: true,
                update: true,
                move_status: true,
                sub_tasks: true,
                board: true,
                milestone: true,
                pull_requests: true,
            },
            config: None,
        },
        TaskProviderManifest {
            id: "gitlab".into(),
            label: "GitLab".into(),
            kind: TaskProviderKind::Gitlab,
            capabilities: TaskCapabilities {
                read: true,
                create: true,
                update: true,
                move_status: true,
                sub_tasks: true,
                board: true,
                milestone: true,
                pull_requests: true,
            },
            config: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_and_commit_follow_team_conventions() {
        let task = Task::local(12, "Add task tracking", "2026-11-25T10:00:00Z");
        assert_eq!(branch_name(&task), "12-add-task-tracking");
        assert_eq!(commit_footer(&task), "Refs #12");
        let long = Task::local(
            3,
            "a".repeat(30) + " " + &"b".repeat(30),
            "2026-11-25T10:00:00Z",
        );
        assert_eq!(branch_name(&long).len(), "3-".len() + 40);
        assert!(!branch_name(&long).ends_with('-'));
        assert!(github_key("badetitou/fluid", 12).ends_with("#12"));
    }

    #[test]
    fn slug_falls_back_to_task_for_empty_or_non_ascii_titles() {
        assert_eq!(task_slug(""), "task");
        assert_eq!(task_slug("  --  "), "task");
        assert_eq!(task_slug("日本語のタイトル"), "task");
        assert_eq!(task_slug("Café déjà vu"), "caf-d-j-vu");
    }
}
