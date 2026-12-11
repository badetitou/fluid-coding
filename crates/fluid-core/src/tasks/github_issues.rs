//! Forge issues as tasks. Pure: the server fetches REST JSON and this module maps it.

use serde_json::Value;

use super::model::{Task, TaskLinks, TaskSource, TaskStatus};
use super::providers::github_key;

/// `owner/repo` from a GitHub remote (https or scp-like ssh). `None` for any other host.
pub fn github_slug(remote: &str) -> Option<String> {
    let remote = remote.trim();
    let rest = remote
        .strip_prefix("git@github.com:")
        .or_else(|| remote.strip_prefix("ssh://git@github.com/"))
        .or_else(|| remote.strip_prefix("https://github.com/"))
        .or_else(|| remote.strip_prefix("http://github.com/"))?;
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = rest.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    if parts.next().is_some() || owner.is_empty() || repo.is_empty() {
        return None;
    }
    Some(format!("{owner}/{repo}"))
}

/// `group/project` from a GitLab-style remote, including nested groups and self-managed hosts.
pub fn gitlab_slug(remote: &str) -> Option<String> {
    let remote = remote.trim();
    let (host, rest) = if let Some(rest) = remote.strip_prefix("git@") {
        rest.split_once(':')?
    } else {
        let rest = remote
            .strip_prefix("ssh://git@")
            .or_else(|| remote.strip_prefix("https://"))
            .or_else(|| remote.strip_prefix("http://"))?;
        rest.split_once('/')?
    };
    if host.eq_ignore_ascii_case("github.com") || host.is_empty() {
        return None;
    }
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let parts = rest.split('/').collect::<Vec<_>>();
    (parts.len() >= 2 && parts.iter().all(|part| !part.is_empty())).then(|| rest.to_string())
}

fn names(value: Option<&Value>, field: &str) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get(field)?.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The number of a GitHub parent issue key (`github:owner/repo#12`) of this repository. `None` for
/// any other repository, provider or malformed key, so a link never crosses repositories.
pub fn github_parent_number(slug: &str, parent_key: &str) -> Option<u64> {
    parent_key
        .strip_prefix("github:")?
        .strip_prefix(slug)?
        .strip_prefix('#')?
        .parse::<u64>()
        .ok()
        .filter(|number| *number > 0)
}

/// The parent key of a GitHub issue from its REST `parent_issue_url`
/// (`https://api.github.com/repos/owner/repo/issues/12`). `None` when there is no parent or the
/// parent lives in another repository.
pub fn github_parent_key(slug: &str, issue: &Value) -> Option<String> {
    let url = issue.get("parent_issue_url")?.as_str()?;
    let (repo_path, number) = url.rsplit_once("/issues/")?;
    if !repo_path.ends_with(&format!("/repos/{slug}")) {
        return None;
    }
    let number = number.parse::<u64>().ok().filter(|number| *number > 0)?;
    Some(github_key(slug, number))
}

/// Drops a parent link whose parent is not in `tasks`, so a child of a closed or hidden issue is
/// shown at the top level instead of disappearing from every board column.
pub fn detach_missing_parents(tasks: &mut [Task]) {
    let keys: std::collections::HashSet<String> =
        tasks.iter().map(|task| task.key.clone()).collect();
    for task in tasks.iter_mut() {
        if task
            .parent
            .as_ref()
            .is_some_and(|parent| !keys.contains(parent))
        {
            task.parent = None;
        }
    }
}

/// Maps one issue from the REST list. `None` for pull requests or malformed entries.
pub fn github_issue_task(slug: &str, issue: &Value) -> Option<Task> {
    if issue.get("pull_request").is_some() {
        return None;
    }
    let number = issue.get("number")?.as_u64()?;
    let status = match issue.get("state")?.as_str()? {
        "closed" => TaskStatus::Done,
        _ => TaskStatus::Todo,
    };
    Some(Task {
        version: 1,
        key: github_key(slug, number),
        source: TaskSource::Github,
        number: Some(number),
        title: issue.get("title")?.as_str()?.to_string(),
        body: issue
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        status,
        parent: github_parent_key(slug, issue),
        children: Vec::new(),
        labels: names(issue.get("labels"), "name"),
        assignees: names(issue.get("assignees"), "login"),
        milestone: issue
            .get("milestone")
            .and_then(|milestone| milestone.get("title"))
            .and_then(Value::as_str)
            .map(str::to_string),
        branch: None,
        remote_url: issue
            .get("html_url")
            .and_then(Value::as_str)
            .map(str::to_string),
        remote_key: Some(format!("{slug}#{number}")),
        autowork: false,
        orchestration: Default::default(),
        created_at: issue.get("created_at")?.as_str()?.to_string(),
        updated_at: issue.get("updated_at")?.as_str()?.to_string(),
        links: TaskLinks::default(),
        nesting: Default::default(),
    })
}

/// Maps one GitLab issue REST value to the normalized task contract.
pub fn gitlab_issue_task(slug: &str, issue: &Value) -> Option<Task> {
    let number = issue.get("iid")?.as_u64()?;
    let status = match issue.get("state")?.as_str()? {
        "closed" => TaskStatus::Done,
        _ => TaskStatus::Todo,
    };
    Some(Task {
        version: 1,
        key: super::providers::gitlab_key(slug, number),
        source: TaskSource::Gitlab,
        number: Some(number),
        title: issue.get("title")?.as_str()?.to_string(),
        body: issue
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        status,
        parent: None,
        children: Vec::new(),
        labels: issue
            .get("labels")
            .and_then(Value::as_array)
            .map(|labels| {
                labels
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        assignees: names(issue.get("assignees"), "username"),
        milestone: issue
            .get("milestone")
            .and_then(|milestone| milestone.get("title"))
            .and_then(Value::as_str)
            .map(str::to_string),
        branch: None,
        remote_url: issue
            .get("web_url")
            .and_then(Value::as_str)
            .map(str::to_string),
        remote_key: Some(format!("{slug}#{number}")),
        autowork: false,
        orchestration: Default::default(),
        created_at: issue.get("created_at")?.as_str()?.to_string(),
        updated_at: issue.get("updated_at")?.as_str()?.to_string(),
        links: TaskLinks::default(),
        nesting: Default::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_slug_from_common_github_remotes() {
        assert_eq!(
            github_slug("git@github.com:badetitou/fluid.git").as_deref(),
            Some("badetitou/fluid")
        );
        assert_eq!(
            github_slug("https://github.com/badetitou/fluid").as_deref(),
            Some("badetitou/fluid")
        );
        assert_eq!(
            github_slug("ssh://git@github.com/a/b.git/").as_deref(),
            Some("a/b")
        );
        assert_eq!(github_slug("https://gitlab.com/a/b"), None);
        assert_eq!(github_slug("https://github.com/a/b/c"), None);
    }

    #[test]
    fn reads_nested_gitlab_slugs() {
        assert_eq!(
            gitlab_slug("git@gitlab.com:group/sub/project.git").as_deref(),
            Some("group/sub/project")
        );
        assert_eq!(
            gitlab_slug("https://gitlab.com/group/project").as_deref(),
            Some("group/project")
        );
        assert_eq!(
            gitlab_slug("git@gitlab.example.com:group/sub/project.git").as_deref(),
            Some("group/sub/project")
        );
        assert_eq!(gitlab_slug("https://github.com/group/project"), None);
    }

    #[test]
    fn maps_an_issue_and_skips_pull_requests() {
        let issue = json!({
            "number": 12,
            "title": "Add tag orphan detection",
            "body": "Details",
            "state": "open",
            "labels": [{ "name": "core" }],
            "assignees": [{ "login": "benoit" }],
            "milestone": { "title": "v0.2" },
            "html_url": "https://github.com/a/b/issues/12",
            "created_at": "2026-11-01T10:00:00Z",
            "updated_at": "2026-11-02T10:00:00Z"
        });
        let task = github_issue_task("a/b", &issue).expect("task");
        assert_eq!(task.key, "github:a/b#12");
        assert_eq!(task.status, TaskStatus::Todo);
        assert_eq!(task.body, "Details");
        assert_eq!(
            task.remote_url.as_deref(),
            Some("https://github.com/a/b/issues/12")
        );
        assert_eq!(task.labels, ["core"]);
        assert_eq!(task.assignees, ["benoit"]);
        assert_eq!(task.milestone.as_deref(), Some("v0.2"));
        assert_eq!(task.remote_key.as_deref(), Some("a/b#12"));

        let pull = json!({ "number": 13, "title": "x", "state": "open", "pull_request": {}, "created_at": "t", "updated_at": "t" });
        assert!(github_issue_task("a/b", &pull).is_none());
    }

    #[test]
    fn reads_the_parent_of_a_sub_issue_in_the_same_repository_only() {
        let child = json!({
            "number": 136, "title": "Child", "state": "open",
            "parent_issue_url": "https://api.github.com/repos/a/b/issues/135",
            "created_at": "t", "updated_at": "t"
        });
        let task = github_issue_task("a/b", &child).expect("task");
        assert_eq!(task.parent.as_deref(), Some("github:a/b#135"));

        let other_repo = json!({
            "number": 136, "title": "Child", "state": "open",
            "parent_issue_url": "https://api.github.com/repos/c/d/issues/9",
            "created_at": "t", "updated_at": "t"
        });
        assert_eq!(
            github_issue_task("a/b", &other_repo).expect("task").parent,
            None
        );
        let no_parent = json!({ "number": 1, "title": "Root", "state": "open", "parent_issue_url": null, "created_at": "t", "updated_at": "t" });
        assert_eq!(
            github_issue_task("a/b", &no_parent).expect("task").parent,
            None
        );
    }

    #[test]
    fn parent_keys_must_belong_to_the_same_repository() {
        assert_eq!(github_parent_number("a/b", "github:a/b#135"), Some(135));
        assert_eq!(github_parent_number("a/b", "github:a/bc#135"), None);
        assert_eq!(github_parent_number("a/b", "github:c/d#135"), None);
        assert_eq!(github_parent_number("a/b", "github:a/b#0"), None);
        assert_eq!(github_parent_number("a/b", "local:135"), None);
        assert_eq!(github_parent_number("a/b", "github:a/b#x"), None);
    }

    #[test]
    fn detaches_a_parent_that_is_not_in_the_snapshot() {
        let mut tasks = vec![
            github_issue_task("a/b", &json!({ "number": 1, "title": "P", "state": "open", "created_at": "t", "updated_at": "t" })).expect("task"),
            github_issue_task("a/b", &json!({ "number": 2, "title": "C", "state": "open", "parent_issue_url": "https://api.github.com/repos/a/b/issues/1", "created_at": "t", "updated_at": "t" })).expect("task"),
            github_issue_task("a/b", &json!({ "number": 3, "title": "Orphan", "state": "open", "parent_issue_url": "https://api.github.com/repos/a/b/issues/99", "created_at": "t", "updated_at": "t" })).expect("task"),
        ];
        detach_missing_parents(&mut tasks);
        assert_eq!(tasks[1].parent.as_deref(), Some("github:a/b#1"));
        assert_eq!(tasks[2].parent, None);
    }

    #[test]
    fn closed_issues_are_done() {
        let issue = json!({ "number": 1, "title": "old", "state": "closed", "created_at": "t", "updated_at": "t" });
        assert_eq!(
            github_issue_task("a/b", &issue).expect("task").status,
            TaskStatus::Done
        );
    }

    #[test]
    fn maps_a_gitlab_issue() {
        let issue = json!({
            "iid": 4, "title": "Ship auth", "description": "Details", "state": "opened",
            "labels": ["backend"], "assignees": [{"username": "alice"}],
            "web_url": "https://gitlab.com/a/b/-/issues/4", "created_at": "t", "updated_at": "u"
        });
        let task = gitlab_issue_task("a/b", &issue).expect("task");
        assert_eq!(task.key, "gitlab:a/b#4");
        assert_eq!(task.body, "Details");
        assert_eq!(
            task.remote_url.as_deref(),
            Some("https://gitlab.com/a/b/-/issues/4")
        );
        assert_eq!(task.labels, ["backend"]);
        assert_eq!(task.assignees, ["alice"]);
    }
}
