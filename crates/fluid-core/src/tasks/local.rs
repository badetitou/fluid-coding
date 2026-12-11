use super::model::{Task, TaskSource, TaskStatus};
use super::providers::local_key;
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TaskError {
    #[error("local issue has no frontmatter")]
    MissingFrontmatter,
    #[error("local issue is missing its id")]
    MissingId,
    #[error("local issue is missing its title")]
    MissingTitle,
    #[error("unknown task status `{0}`")]
    UnknownStatus(String),
    #[error("invalid id `{0}`")]
    InvalidId(String),
}

pub(super) type Meta = BTreeMap<String, Option<String>>;

/// A parsed local issue plus what the file said that the `Task` cannot carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedIssue {
    pub task: Task,
    /// Original `status:` token as written in the file, `None` when the key was absent.
    pub status_token: Option<String>,
    /// Non-fatal problems, e.g. an unknown status that loaded as `todo`.
    pub warnings: Vec<String>,
}

/// Parse the badetitou-team local issue format: Markdown with `key: value` frontmatter. Unknown keys
/// are preserved so `board.py` and existing project workflows keep working.
pub fn parse_local_markdown(text: &str) -> Result<Task, TaskError> {
    parse_local_issue(text).map(|issue| issue.task)
}

/// Like [`parse_local_markdown`], also reporting the original status token and warnings. An unknown
/// status loads as `todo` with a warning instead of dropping the issue (ADR-0032 rule 4).
pub fn parse_local_issue(text: &str) -> Result<ParsedIssue, TaskError> {
    let (meta, body) = split_frontmatter(text)?;
    let id = required(&meta, "id")?;
    let number = id
        .parse::<u64>()
        .map_err(|_| TaskError::InvalidId(id.clone()))?;
    let title = required(&meta, "title")?;
    let status_text = meta
        .get("status")
        .and_then(Option::as_deref)
        .unwrap_or("todo");
    let mut warnings = Vec::new();
    let status = TaskStatus::parse(status_text).unwrap_or_else(|| {
        warnings.push(TaskError::UnknownStatus(status_text.to_string()).to_string());
        TaskStatus::Todo
    });
    let created_at = normalize_date(meta.get("created").and_then(Option::as_deref));
    let updated_at = meta
        .get("updated")
        .and_then(Option::as_deref)
        .map(|value| normalize_date(Some(value)))
        .unwrap_or_else(|| created_at.clone());
    let remote_url = optional(&meta, "remote");
    let remote_key =
        optional(&meta, "remote_key").or_else(|| derive_remote_key(remote_url.as_deref()));

    let task = Task {
        version: 1,
        key: local_key(number),
        source: TaskSource::Local,
        number: Some(number),
        title,
        body: body.trim_end().to_string(),
        status,
        parent: optional(&meta, "parent")
            .and_then(|value| value.parse::<u64>().ok())
            .map(local_key),
        children: Vec::new(),
        labels: list(&meta, "labels"),
        assignees: list(&meta, "assignees"),
        milestone: optional(&meta, "milestone"),
        branch: optional(&meta, "branch"),
        remote_url,
        remote_key,
        autowork: meta
            .get("autowork")
            .and_then(Option::as_deref)
            .is_some_and(|value| matches!(value.trim(), "true" | "yes" | "1")),
        orchestration: meta
            .get("orchestration")
            .and_then(Option::as_deref)
            .map(super::orchestration_setting::Orchestration::parse)
            .unwrap_or_default(),
        created_at,
        updated_at,
        links: super::model::TaskLinks {
            changes: list(&meta, "changes"),
            pull_requests: list(&meta, "pull_requests"),
        },
        nesting: Default::default(),
    };
    Ok(ParsedIssue {
        task,
        status_token: meta
            .get("status")
            .and_then(Option::as_deref)
            .map(str::to_string),
        warnings,
    })
}

/// Serialize in the exact shape local-flow's `board.py` expects, plus optional fluid keys.
pub fn serialize_local_markdown(task: &Task) -> String {
    let lines = vec![
        "---".to_string(),
        kv("id", task.number.map(|number| number.to_string())),
        kv("title", Some(single_line(&task.title))),
        kv("status", Some(task.status.frontmatter().to_string())),
        kv(
            "parent",
            task.parent
                .as_deref()
                .and_then(|key| key.strip_prefix("local:"))
                .map(str::to_string),
        ),
        kv("branch", task.branch.clone()),
        kv("remote", task.remote_url.clone()),
        kv(
            "autowork",
            if task.autowork {
                Some("true".to_string())
            } else {
                None
            },
        ),
        kv(
            "orchestration",
            (!task.orchestration.is_off()).then(|| task.orchestration.frontmatter().to_string()),
        ),
        kv("created", Some(task.created_at.clone())),
        kv("updated", Some(task.updated_at.clone())),
        kv("labels", joined(&task.labels)),
        kv("assignees", joined(&task.assignees)),
        kv("milestone", task.milestone.clone()),
        kv("remote_key", task.remote_key.clone()),
        kv("changes", joined(&task.links.changes)),
        kv("pull_requests", joined(&task.links.pull_requests)),
        "---".to_string(),
    ];
    let body = if task.body.trim().is_empty() {
        default_body()
    } else {
        task.body.trim_end().to_string()
    };
    format!("{}\n{}", lines.join("\n"), body)
}

pub fn default_body() -> String {
    "## Context\n\n## Acceptance criteria\n- [ ] \n\n## Out of scope\n".to_string()
}

pub(super) fn split_frontmatter(text: &str) -> Result<(Meta, String), TaskError> {
    let text = text.trim_start();
    let rest = text
        .strip_prefix("---\n")
        .ok_or(TaskError::MissingFrontmatter)?;
    let (head, body) = rest
        .split_once("\n---")
        .ok_or(TaskError::MissingFrontmatter)?;
    let mut meta = BTreeMap::new();
    for line in head.lines() {
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim();
            let value = if value.is_empty() || value == "null" {
                None
            } else {
                Some(value.to_string())
            };
            meta.insert(key.trim().to_string(), value);
        }
    }
    Ok((meta, body.trim_start_matches(['\n', '\r']).to_string()))
}

fn required(meta: &Meta, key: &str) -> Result<String, TaskError> {
    meta.get(key)
        .and_then(Option::as_deref)
        .map(str::to_string)
        .ok_or(match key {
            "id" => TaskError::MissingId,
            "title" => TaskError::MissingTitle,
            _ => TaskError::MissingFrontmatter,
        })
}

fn optional(meta: &Meta, key: &str) -> Option<String> {
    meta.get(key).and_then(Option::as_deref).map(str::to_string)
}

fn list(meta: &Meta, key: &str) -> Vec<String> {
    optional(meta, key)
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn joined(values: &[String]) -> Option<String> {
    if values.is_empty() {
        None
    } else {
        Some(values.join(", "))
    }
}

pub(super) fn kv(key: &str, value: Option<String>) -> String {
    format!("{}: {}", key, value.unwrap_or_else(|| "null".into()))
}

pub(super) fn single_line(value: &str) -> String {
    value.replace(['\r', '\n'], " ")
}

fn normalize_date(value: Option<&str>) -> String {
    match value {
        Some(value) if value.len() == 10 => format!("{value}T00:00:00Z"),
        Some(value) => value.to_string(),
        None => "2026-01-01T00:00:00Z".to_string(),
    }
}

fn derive_remote_key(url: Option<&str>) -> Option<String> {
    let url = url?;
    if let Some(rest) = url.strip_prefix("https://github.com/") {
        let mut parts = rest.split('/');
        let owner = parts.next()?;
        let repo = parts.next()?;
        let number = parts.nth(1)?.trim_end_matches('/');
        return Some(super::providers::github_key(
            &format!("{owner}/{repo}"),
            number.parse().ok()?,
        ));
    }
    if let Some(rest) = url
        .strip_prefix("https://gitlab.com/")
        .or_else(|| url.strip_prefix("http://gitlab.com/"))
    {
        let (path, tail) = rest.split_once("/-/issues/")?;
        let number = tail.trim_end_matches('/');
        return Some(super::providers::gitlab_key(path, number.parse().ok()?));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "---\nid: 12\ntitle: Add task tracking\nstatus: in-progress\nparent: 4\nbranch: 12-add-task-tracking\nremote: null\ncreated: 2026-11-25\nlabels: core, tasks\n---\n## Context\nNeed a board.\n\n## Acceptance criteria\n- [ ] Local issues\n- [x] Rust model\n\n## Out of scope\nHosted sync.\n";

    #[test]
    fn parses_a_local_flow_issue() {
        let task = parse_local_markdown(SAMPLE).expect("parse");
        assert_eq!(task.key, "local:12");
        assert_eq!(task.status, TaskStatus::InProgress);
        assert_eq!(task.parent.as_deref(), Some("local:4"));
        assert_eq!(task.labels, vec!["core", "tasks"]);
        assert_eq!(task.branch.as_deref(), Some("12-add-task-tracking"));
    }

    #[test]
    fn serializes_back_to_local_flow_shape() {
        let task = parse_local_markdown(SAMPLE).expect("parse");
        let text = serialize_local_markdown(&task);
        assert!(text.starts_with("---\nid: 12\ntitle: Add task tracking\nstatus: in-progress\n"));
        assert!(text.contains("## Acceptance criteria"));
        assert_eq!(
            parse_local_markdown(&text).expect("reparse").title,
            task.title
        );
    }

    #[test]
    fn autowork_round_trips_through_local_markdown() {
        let mut task = parse_local_markdown(SAMPLE).expect("parse");
        assert!(!task.autowork);
        task.autowork = true;
        let text = serialize_local_markdown(&task);
        assert!(text.contains("autowork: true"));
        let round = parse_local_markdown(&text).expect("reparse");
        assert!(round.autowork);
    }

    #[test]
    fn derives_remote_keys_from_urls() {
        assert_eq!(
            derive_remote_key(Some("https://github.com/badetitou/fluid/issues/42")),
            Some("github:badetitou/fluid#42".into())
        );
        assert_eq!(
            derive_remote_key(Some("https://gitlab.com/group/project/-/issues/7")),
            Some("gitlab:group/project#7".into())
        );
    }

    #[test]
    fn rejects_invalid_frontmatter() {
        assert_eq!(
            parse_local_markdown("no frontmatter").err(),
            Some(TaskError::MissingFrontmatter)
        );
        assert_eq!(
            parse_local_markdown("---\ntitle: X\n---\n").err(),
            Some(TaskError::MissingId)
        );
    }
}
