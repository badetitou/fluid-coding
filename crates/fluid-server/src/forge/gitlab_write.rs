//! GitLab issues and merge-request writes. Request shapes are pure functions so they are tested
//! without a server. GitLab has no native sub-issue link here, so the plugin does not offer it.

use fluid_core::{CreatedReview, ForgeCredentials, NewIssue, NewReview, PluginError};
use reqwest::{Client, Method};
use serde_json::{Value, json};

use super::{
    forge_error,
    http::{ForgeHttp, encode_path, valid_project},
};

pub(super) async fn list_issues(
    client: &Client,
    credentials: &ForgeCredentials,
    slug: &str,
) -> Result<Vec<Value>, PluginError> {
    ForgeHttp::new(client, credentials)
        .get_array(&format!(
            "/projects/{}/issues?state=opened&per_page=100",
            encode_path(slug)
        ))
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
    let url = created.get("web_url").and_then(Value::as_str);
    let number = created.get("iid").and_then(Value::as_u64);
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
        format!("/projects/{}/issues", encode_path(slug)),
        json!({
            "title": issue.title,
            "description": issue.body,
            "labels": issue.labels.join(","),
        }),
    )
}

fn close_request(slug: &str, number: u64) -> (Method, String, Value) {
    (
        Method::PUT,
        format!("/projects/{}/issues/{number}", encode_path(slug)),
        json!({ "state_event": "close" }),
    )
}

fn merge_request(slug: &str, number: u64) -> (Method, String, Value) {
    (
        Method::PUT,
        format!(
            "/projects/{}/merge_requests/{number}/merge",
            encode_path(slug)
        ),
        json!({}),
    )
}

fn create_request(slug: &str, review: &NewReview) -> (String, Value) {
    (
        format!("/projects/{}/merge_requests", encode_path(slug)),
        json!({
            "title": review.title,
            "description": review.body,
            "source_branch": review.head,
            "target_branch": review.base,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_use_gitlabs_verbs_paths_and_payloads() {
        let (method, path, payload) = close_request("group/repo", 3);
        assert_eq!(method, Method::PUT);
        assert_eq!(path, "/projects/group%2Frepo/issues/3");
        assert_eq!(payload, json!({ "state_event": "close" }));

        let (method, path, _) = merge_request("group/repo", 3);
        assert_eq!(method, Method::PUT);
        assert_eq!(path, "/projects/group%2Frepo/merge_requests/3/merge");
    }

    #[test]
    fn issue_requests_join_labels_into_one_string() {
        let issue = NewIssue {
            title: "A task".into(),
            body: "Body".into(),
            labels: vec!["agents".into(), "tasks".into()],
        };
        let (path, payload) = issue_request("group/sub/repo", &issue);
        assert_eq!(path, "/projects/group%2Fsub%2Frepo/issues");
        assert_eq!(payload["description"], "Body");
        assert_eq!(payload["labels"], "agents,tasks");
    }
}
