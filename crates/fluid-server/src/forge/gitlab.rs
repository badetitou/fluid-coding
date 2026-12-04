//! GitLab REST adapter for cloud and self-hosted instances. Read-only MR list/detail endpoints.

use fluid_core::{
    ForgeCheck, ForgeCheckStatus, ForgeCommit, ForgeCredentials, ForgeFileChange, ForgeFileStatus,
    ForgeKind, ForgeReviewDetail, ForgeReviewState, ForgeReviewSummary, PluginError, review_id,
};
use reqwest::Client;
use serde_json::Value;

use super::{
    UNKNOWN_REVIEW, forge_error,
    http::{ForgeHttp, array_field, encode_path, str_field, u64_field, valid_project},
};

pub(super) async fn list_reviews(
    client: &Client,
    account: &ForgeCredentials,
) -> Result<Vec<ForgeReviewSummary>, PluginError> {
    let http = ForgeHttp::new(client, account);
    let projects = http.get("/projects?membership=true&per_page=100").await?;
    let mut reviews = Vec::new();
    for project in projects
        .as_ref()
        .map(|value| array_field(value, ""))
        .unwrap_or_default()
    {
        let path = str_field(project, "path_with_namespace");
        if !valid_project(&path) {
            continue;
        }
        let request = format!(
            "/projects/{}/merge_requests?state=all&per_page=100",
            encode_path(&path)
        );
        let Some(mrs) = http.get(&request).await? else {
            continue;
        };
        for mr in array_field(&mrs, "") {
            if let Some(summary) = summary(&account.account_id, &path, mr) {
                reviews.push(summary);
            }
        }
    }
    Ok(reviews)
}

/// Open merge requests of one project, for the board's delivery status.
pub(super) async fn open_reviews(
    client: &Client,
    account: &ForgeCredentials,
    project: &str,
) -> Result<Vec<ForgeReviewSummary>, PluginError> {
    let http = ForgeHttp::new(client, account);
    let path = format!(
        "/projects/{}/merge_requests?state=opened&per_page=100",
        encode_path(project)
    );
    let Some(mrs) = http.get(&path).await? else {
        return Ok(Vec::new());
    };
    Ok(array_field(&mrs, "")
        .iter()
        .filter_map(|mr| summary(&account.account_id, project, mr))
        .collect())
}

pub(super) async fn get_review(
    client: &Client,
    account: &ForgeCredentials,
    project: &str,
    number: u64,
) -> Result<ForgeReviewDetail, PluginError> {
    let http = ForgeHttp::new(client, account);
    let encoded = encode_path(project);
    let path = format!("/projects/{encoded}/merge_requests/{number}");
    let mr = http
        .get(&path)
        .await?
        .ok_or_else(|| forge_error(UNKNOWN_REVIEW))?;
    let summary =
        summary(&account.account_id, project, &mr).ok_or_else(|| forge_error(UNKNOWN_REVIEW))?;

    let changes = http.get(&format!("{path}/changes")).await?;
    let commits = http.get(&format!("{path}/commits")).await?;
    let checks = load_checks(&http, &path).await?;

    Ok(ForgeReviewDetail {
        summary,
        body: str_field(&mr, "description"),
        files: changes
            .as_ref()
            .map(|value| {
                array_field(value, "changes")
                    .iter()
                    .map(file_change)
                    .collect()
            })
            .unwrap_or_default(),
        commits: commits
            .as_ref()
            .map(|value| array_field(value, "").iter().map(commit).collect())
            .unwrap_or_default(),
        checks,
    })
}

fn summary(account_id: &str, project: &str, mr: &Value) -> Option<ForgeReviewSummary> {
    let number = u64_field(mr, "iid");
    if number == 0 {
        return None;
    }
    let state = match str_field(mr, "state").as_str() {
        "merged" => ForgeReviewState::Merged,
        "closed" => ForgeReviewState::Closed,
        _ => ForgeReviewState::Open,
    };
    Some(ForgeReviewSummary {
        id: review_id(ForgeKind::GitLab, project, number),
        account_id: account_id.to_string(),
        kind: ForgeKind::GitLab,
        title: str_field(mr, "title"),
        author: str_field(mr, "author.username"),
        state,
        source_branch: str_field(mr, "source_branch"),
        target_branch: str_field(mr, "target_branch"),
        draft: mr
            .get("draft")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
            || mr
                .get("work_in_progress")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
        url: str_field(mr, "web_url"),
        updated_at: str_field(mr, "updated_at"),
    })
}

fn file_change(change: &Value) -> ForgeFileChange {
    let status = if change.get("new_file").and_then(Value::as_bool) == Some(true) {
        ForgeFileStatus::Added
    } else if change.get("deleted_file").and_then(Value::as_bool) == Some(true) {
        ForgeFileStatus::Removed
    } else if change.get("renamed_file").and_then(Value::as_bool) == Some(true) {
        ForgeFileStatus::Renamed
    } else {
        ForgeFileStatus::Modified
    };
    let diff = str_field(change, "diff");
    let (mut additions, mut deletions) = (0u32, 0u32);
    for line in diff.lines() {
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        if line.starts_with('+') {
            additions = additions.saturating_add(1);
        } else if line.starts_with('-') {
            deletions = deletions.saturating_add(1);
        }
    }
    ForgeFileChange {
        path: {
            let path = str_field(change, "new_path");
            if path.is_empty() {
                str_field(change, "old_path")
            } else {
                path
            }
        },
        status,
        additions,
        deletions,
        patch: if diff.is_empty() { None } else { Some(diff) },
    }
}

fn commit(entry: &Value) -> ForgeCommit {
    let sha = str_field(entry, "id");
    let sha = if sha.is_empty() {
        str_field(entry, "sha")
    } else {
        sha
    };
    let message = str_field(entry, "title");
    let message = if message.is_empty() {
        str_field(entry, "message")
    } else {
        message
    };
    ForgeCommit {
        sha,
        message,
        author: str_field(entry, "author_name"),
    }
}

async fn load_checks(http: &ForgeHttp<'_>, mr_path: &str) -> Result<Vec<ForgeCheck>, PluginError> {
    let Some(statuses) = http.get(&format!("{mr_path}/statuses")).await? else {
        return Ok(vec![unknown_check()]);
    };
    let checks: Vec<ForgeCheck> = array_field(&statuses, "")
        .iter()
        .map(|status| {
            let url = str_field(status, "target_url");
            ForgeCheck {
                name: str_field(status, "name"),
                status: status_state(status),
                url: if url.is_empty() { None } else { Some(url) },
            }
        })
        .collect();
    if checks.is_empty() {
        return Ok(vec![unknown_check()]);
    }
    Ok(checks)
}

fn status_state(status: &Value) -> ForgeCheckStatus {
    match str_field(status, "status").as_str() {
        "success" => ForgeCheckStatus::Passed,
        "failed" | "failure" | "error" => ForgeCheckStatus::Failed,
        "pending" | "running" => ForgeCheckStatus::Pending,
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
