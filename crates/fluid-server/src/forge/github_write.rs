//! GitHub issues and pull-request writes: list/create/close issues, sub-issue links, open and merge
//! a pull request. Request shapes are pure functions so they are tested without a server.

use fluid_core::{CreatedReview, ForgeCredentials, NewIssue, NewReview, PluginError};
use reqwest::{Client, Method};
use serde_json::{Value, json};

use super::{
    forge_error,
    http::{ForgeHttp, valid_project},
};

pub(super) async fn list_issues(
    client: &Client,
    credentials: &ForgeCredentials,
    slug: &str,
) -> Result<Vec<Value>, PluginError> {
    ForgeHttp::new(client, credentials)
        .get_array(&format!("/repos/{slug}/issues?state=open&per_page=100"))
        .await
}

pub(super) async fn create_issue(
    client: &Client,
    credentials: &ForgeCredentials,
    slug: &str,
    issue: &NewIssue,
) -> Result<Value, PluginError> {
    let (path, payload) = issue_request(slug, issue);
    ForgeHttp::new(client, credentials)
        .post(&path, &payload)
        .await
}

pub(super) async fn link_sub_issue(
    client: &Client,
    credentials: &ForgeCredentials,
    slug: &str,
    parent_number: u64,
    child_id: u64,
) -> Result<(), PluginError> {
    if !valid_project(slug) || parent_number == 0 || child_id == 0 {
        return Err(forge_error("invalid sub-issue reference"));
    }
    let (path, payload) = sub_issue_request(slug, parent_number, child_id);
    ForgeHttp::new(client, credentials)
        .post(&path, &payload)
        .await
        .map(|_| ())
}

pub(super) async fn close_issue(
    client: &Client,
    credentials: &ForgeCredentials,
    slug: &str,
    number: u64,
) -> Result<(), PluginError> {
    if !valid_project(slug) || number == 0 {
        return Err(forge_error("invalid issue reference"));
    }
    let (method, path, payload) = close_request(slug, number);
    ForgeHttp::new(client, credentials)
        .update(method, &path, &payload)
        .await
        .map(|_| ())
}

pub(super) async fn merge_review(
    client: &Client,
    credentials: &ForgeCredentials,
    slug: &str,
    number: u64,
) -> Result<(), PluginError> {
    if !valid_project(slug) || number == 0 {
        return Err(forge_error("invalid review reference"));
    }
    let (method, path, payload) = merge_request(slug, number);
    ForgeHttp::new(client, credentials)
        .update(method, &path, &payload)
        .await
        .map(|_| ())
}

/// Moves an open pull request onto another base branch (`PATCH /pulls/{n}` with `base`).
pub(super) async fn retarget_review(
    client: &Client,
    credentials: &ForgeCredentials,
    slug: &str,
    number: u64,
    base: &str,
) -> Result<(), PluginError> {
    if !valid_project(slug) || number == 0 || base.trim().is_empty() {
        return Err(forge_error("invalid review reference"));
    }
    let (method, path, payload) = retarget_request(slug, number, base);
    tracing::info!(slug, number, base, "retargeting pull request");
    ForgeHttp::new(client, credentials)
        .update(method, &path, &payload)
        .await
        .map(|_| ())
}

pub(super) async fn create_review(
    client: &Client,
    credentials: &ForgeCredentials,
    slug: &str,
    review: &NewReview,
) -> Result<CreatedReview, PluginError> {
    if !valid_project(slug) || review.title.trim().is_empty() || review.head.is_empty() {
        return Err(forge_error("invalid review request"));
    }
    let (path, payload) = create_request(slug, review);
    let created = ForgeHttp::new(client, credentials)
        .post_reporting(&path, &payload)
        .await?;
    let url = created.get("html_url").and_then(Value::as_str);
    let number = created.get("number").and_then(Value::as_u64);
    match (url, number) {
        (Some(url), Some(number)) => Ok(CreatedReview {
            number,
            url: url.to_string(),
        }),
        _ => Err(forge_error("invalid forge response")),
    }
}

fn issue_request(slug: &str, issue: &NewIssue) -> (String, Value) {
    (
        format!("/repos/{slug}/issues"),
        json!({ "title": issue.title, "body": issue.body, "labels": issue.labels }),
    )
}

fn sub_issue_request(slug: &str, parent_number: u64, child_id: u64) -> (String, Value) {
    (
        format!("/repos/{slug}/issues/{parent_number}/sub_issues"),
        json!({ "sub_issue_id": child_id }),
    )
}

fn close_request(slug: &str, number: u64) -> (Method, String, Value) {
    (
        Method::PATCH,
        format!("/repos/{slug}/issues/{number}"),
        json!({ "state": "closed" }),
    )
}

fn merge_request(slug: &str, number: u64) -> (Method, String, Value) {
    (
        Method::PUT,
        format!("/repos/{slug}/pulls/{number}/merge"),
        json!({}),
    )
}

fn retarget_request(slug: &str, number: u64, base: &str) -> (Method, String, Value) {
    (
        Method::PATCH,
        format!("/repos/{slug}/pulls/{number}"),
        json!({ "base": base }),
    )
}

fn create_request(slug: &str, review: &NewReview) -> (String, Value) {
    (
        format!("/repos/{slug}/pulls"),
        json!({
            "title": review.title,
            "body": review.body,
            "head": review.head,
            "base": review.base,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_use_githubs_verbs_paths_and_payloads() {
        let (method, path, payload) = close_request("owner/repo", 7);
        assert_eq!(method, Method::PATCH);
        assert_eq!(path, "/repos/owner/repo/issues/7");
        assert_eq!(payload, json!({ "state": "closed" }));

        let (method, path, _) = merge_request("owner/repo", 8);
        assert_eq!(method, Method::PUT);
        assert_eq!(path, "/repos/owner/repo/pulls/8/merge");

        let (path, payload) = sub_issue_request("owner/repo", 135, 6694694221);
        assert_eq!(path, "/repos/owner/repo/issues/135/sub_issues");
        assert_eq!(payload, json!({ "sub_issue_id": 6694694221u64 }));
    }

    #[test]
    fn a_retarget_patches_the_pull_with_its_new_base() {
        let (method, path, payload) = retarget_request("owner/repo", 9, "main");
        assert_eq!(method, Method::PATCH);
        assert_eq!(path, "/repos/owner/repo/pulls/9");
        assert_eq!(payload, json!({ "base": "main" }));
    }

    #[test]
    fn a_created_pull_names_its_base_branch() {
        let review = NewReview {
            title: "T".into(),
            body: "B".into(),
            head: "2-child".into(),
            base: "1-parent".into(),
        };
        let (path, payload) = create_request("owner/repo", &review);
        assert_eq!(path, "/repos/owner/repo/pulls");
        assert_eq!(payload["base"], "1-parent");
    }

    #[test]
    fn issue_requests_carry_title_body_and_labels() {
        let issue = NewIssue {
            title: "A task".into(),
            body: "Body".into(),
            labels: vec!["agents".into(), "tasks".into()],
        };
        let (path, payload) = issue_request("owner/repo", &issue);
        assert_eq!(path, "/repos/owner/repo/issues");
        assert_eq!(payload["title"], "A task");
        assert_eq!(payload["body"], "Body");
        assert_eq!(payload["labels"], json!(issue.labels));
    }
}
