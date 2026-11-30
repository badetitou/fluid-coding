//! GitHub REST adapter. Only reads: PR list, one PR, files, commits and check runs/statuses.

use fluid_core::{
    ForgeCheck, ForgeCheckStatus, ForgeCommit, ForgeFileChange, ForgeFileStatus, ForgeKind,
    ForgeReviewDetail, ForgeReviewState, ForgeReviewSummary, LinkCandidate, PluginError, review_id,
};
use reqwest::Client;
use serde_json::Value;

use super::{
    StoredAccount, UNKNOWN_REVIEW, forge_error,
    http::{ForgeHttp, array_field, str_field, u64_field, valid_project},
};

pub(super) async fn list_reviews(
    client: &Client,
    account: &StoredAccount,
) -> Result<Vec<ForgeReviewSummary>, PluginError> {
    let http = ForgeHttp::new(client, account);
    let repos = http
        .get("/user/repos?per_page=100&affiliation=owner,collaborator,organization_member")
        .await?;
    let mut reviews = Vec::new();
    for repo in repos
        .as_ref()
        .map(|value| array_field(value, ""))
        .unwrap_or_default()
    {
        let project = str_field(repo, "full_name");
        if !valid_project(&project) {
            continue;
        }
        let path = format!("/repos/{project}/pulls?state=all&per_page=100");
        let Some(pulls) = http.get(&path).await? else {
            continue;
        };
        for pull in array_field(&pulls, "") {
            if let Some(summary) = summary(&account.public.id, &project, pull) {
                reviews.push(summary);
            }
        }
    }
    Ok(reviews)
}

/// Requests of one repository (open and closed) with the body and head commit that linking needs.
/// Only the most recent 100 are read: a task's request is opened near the time the task is worked.
pub(super) async fn repo_candidates(
    client: &Client,
    account: &StoredAccount,
    slug: &str,
) -> Result<Vec<LinkCandidate>, PluginError> {
    let http = ForgeHttp::new(client, account);
    let Some(pulls) = http
        .get(&format!("/repos/{slug}/pulls?state=all&per_page=100"))
        .await?
    else {
        return Ok(Vec::new());
    };
    Ok(array_field(&pulls, "")
        .iter()
        .filter_map(|pull| {
            Some(LinkCandidate {
                number: u64_field(pull, "number"),
                review: summary(&account.public.id, slug, pull)?,
                body: str_field(pull, "body"),
                head_sha: str_field(pull, "head.sha"),
            })
        })
        .collect())
}

/// The CI checks of one commit, or an empty list when the commit has none.
pub(super) async fn commit_checks(
    client: &Client,
    account: &StoredAccount,
    project: &str,
    sha: &str,
) -> Result<Vec<ForgeCheck>, PluginError> {
    let http = ForgeHttp::new(client, account);
    load_check_items(&http, project, sha).await
}

/// Whether the forge reports a merge conflict on one request. The list endpoint omits `mergeable`,
/// so this reads the request itself. `null` (GitHub still computing it) is not a conflict.
pub(super) async fn is_conflicting(
    client: &Client,
    account: &StoredAccount,
    project: &str,
    number: u64,
) -> Result<bool, PluginError> {
    let http = ForgeHttp::new(client, account);
    let pull = http
        .get(&format!("/repos/{project}/pulls/{number}"))
        .await?;
    Ok(pull
        .and_then(|pull| pull.get("mergeable").and_then(Value::as_bool))
        .is_some_and(|mergeable| !mergeable))
}

/// Open pull requests of one repository, for the board's delivery status.
pub(super) async fn open_reviews(
    client: &Client,
    account: &StoredAccount,
    slug: &str,
) -> Result<Vec<ForgeReviewSummary>, PluginError> {
    let http = ForgeHttp::new(client, account);
    let Some(pulls) = http
        .get(&format!("/repos/{slug}/pulls?state=open&per_page=100"))
        .await?
    else {
        return Ok(Vec::new());
    };
    Ok(array_field(&pulls, "")
        .iter()
        .filter_map(|pull| summary(&account.public.id, slug, pull))
        .collect())
}

pub(super) async fn get_review(
    client: &Client,
    account: &StoredAccount,
    project: &str,
    number: u64,
) -> Result<ForgeReviewDetail, PluginError> {
    let http = ForgeHttp::new(client, account);
    let path = format!("/repos/{project}/pulls/{number}");
    let pull = http
        .get(&path)
        .await?
        .ok_or_else(|| forge_error(UNKNOWN_REVIEW))?;
    let summary =
        summary(&account.public.id, project, &pull).ok_or_else(|| forge_error(UNKNOWN_REVIEW))?;

    let files = http.get(&format!("{path}/files")).await?;
    let commits = http.get(&format!("{path}/commits")).await?;
    let sha = str_field(&pull, "head.sha");
    let checks = load_checks(&http, project, &sha).await?;

    Ok(ForgeReviewDetail {
        summary,
        body: str_field(&pull, "body"),
        files: files
            .as_ref()
            .map(|value| array_field(value, "").iter().map(file_change).collect())
            .unwrap_or_default(),
        commits: commits
            .as_ref()
            .map(|value| array_field(value, "").iter().map(commit).collect())
            .unwrap_or_default(),
        checks,
    })
}

fn summary(account_id: &str, project: &str, pull: &Value) -> Option<ForgeReviewSummary> {
    let number = u64_field(pull, "number");
    if number == 0 {
        return None;
    }
    let state = if pull.get("merged_at").is_some_and(|value| !value.is_null()) {
        ForgeReviewState::Merged
    } else if str_field(pull, "state") == "closed" {
        ForgeReviewState::Closed
    } else {
        ForgeReviewState::Open
    };
    Some(ForgeReviewSummary {
        id: review_id(ForgeKind::GitHub, project, number),
        account_id: account_id.to_string(),
        kind: ForgeKind::GitHub,
        title: str_field(pull, "title"),
        author: str_field(pull, "user.login"),
        state,
        source_branch: str_field(pull, "head.ref"),
        target_branch: str_field(pull, "base.ref"),
        draft: pull.get("draft").and_then(Value::as_bool).unwrap_or(false),
        url: str_field(pull, "html_url"),
        updated_at: str_field(pull, "updated_at"),
    })
}

fn file_change(file: &Value) -> ForgeFileChange {
    let status = match str_field(file, "status").as_str() {
        "added" => ForgeFileStatus::Added,
        "removed" => ForgeFileStatus::Removed,
        "renamed" => ForgeFileStatus::Renamed,
        _ => ForgeFileStatus::Modified,
    };
    ForgeFileChange {
        path: str_field(file, "filename"),
        status,
        additions: count_field(file, "additions"),
        deletions: count_field(file, "deletions"),
        patch: file
            .get("patch")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

fn count_field(value: &Value, key: &str) -> u32 {
    u64_field(value, key).min(u32::MAX as u64) as u32
}

fn commit(entry: &Value) -> ForgeCommit {
    ForgeCommit {
        sha: str_field(entry, "sha"),
        message: str_field(entry, "commit.message"),
        author: {
            let name = str_field(entry, "commit.author.name");
            if name.is_empty() {
                str_field(entry, "author.login")
            } else {
                name
            }
        },
    }
}

/// The checks of a review's head commit, with one placeholder when the forge reports none.
async fn load_checks(
    http: &ForgeHttp<'_>,
    project: &str,
    sha: &str,
) -> Result<Vec<ForgeCheck>, PluginError> {
    let checks = load_check_items(http, project, sha).await?;
    Ok(if checks.is_empty() {
        vec![unknown_check()]
    } else {
        checks
    })
}

/// Check runs first, then commit statuses. An empty list means the commit has no checks.
async fn load_check_items(
    http: &ForgeHttp<'_>,
    project: &str,
    sha: &str,
) -> Result<Vec<ForgeCheck>, PluginError> {
    if sha.is_empty() || !sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(Vec::new());
    }
    if let Some(runs) = http
        .get(&format!(
            "/repos/{project}/commits/{sha}/check-runs?per_page=100"
        ))
        .await?
    {
        let checks: Vec<ForgeCheck> = array_field(&runs, "check_runs")
            .iter()
            .map(|run| {
                check(
                    str_field(run, "name"),
                    check_run_status(run),
                    str_field(run, "html_url"),
                )
            })
            .collect();
        if !checks.is_empty() {
            return Ok(checks);
        }
    }
    if let Some(statuses) = http
        .get(&format!(
            "/repos/{project}/commits/{sha}/statuses?per_page=100"
        ))
        .await?
    {
        return Ok(array_field(&statuses, "")
            .iter()
            .map(|status| {
                check(
                    str_field(status, "context"),
                    status_state(status),
                    str_field(status, "target_url"),
                )
            })
            .collect());
    }
    Ok(Vec::new())
}

fn check(name: String, status: ForgeCheckStatus, url: String) -> ForgeCheck {
    ForgeCheck {
        name,
        status,
        url: if url.is_empty() { None } else { Some(url) },
    }
}

fn check_run_status(run: &Value) -> ForgeCheckStatus {
    match str_field(run, "conclusion").as_str() {
        // A skipped or neutral run does not block the request: it counts as not failing.
        "success" | "skipped" | "neutral" => ForgeCheckStatus::Passed,
        "failure" | "error" | "timed_out" | "action_required" | "cancelled" => {
            ForgeCheckStatus::Failed
        }
        "" if matches!(
            str_field(run, "status").as_str(),
            "queued" | "in_progress" | "pending"
        ) =>
        {
            ForgeCheckStatus::Pending
        }
        _ => ForgeCheckStatus::Unknown,
    }
}

fn status_state(status: &Value) -> ForgeCheckStatus {
    match str_field(status, "state").as_str() {
        "success" => ForgeCheckStatus::Passed,
        "failure" | "error" => ForgeCheckStatus::Failed,
        "pending" => ForgeCheckStatus::Pending,
        _ => ForgeCheckStatus::Unknown,
    }
}

fn unknown_check() -> ForgeCheck {
    ForgeCheck {
        name: "checks".to_string(),
        status: ForgeCheckStatus::Unknown,
        url: None,
    }
}
