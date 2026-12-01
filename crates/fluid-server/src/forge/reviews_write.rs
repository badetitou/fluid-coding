//! Writes to pull/merge requests of the active repository: merging (#98, a task dropped on the Done
//! column merges its open request) and opening one from a task branch (#209). A refused write is an
//! error carrying the forge's message, never a silent success.

use fluid_core::{ForgeKind, PluginError};
use reqwest::Method;
use serde_json::{Value, json};

use super::{
    ForgeService, forge_error,
    http::{ForgeHttp, encode_path, valid_project},
};

impl ForgeService {
    /// Merges one open pull/merge request (`number` in the repository `slug`) with the connected
    /// account of that forge.
    pub(crate) async fn merge_review(
        &self,
        kind: ForgeKind,
        slug: &str,
        number: u64,
    ) -> Result<(), PluginError> {
        if !valid_project(slug) || number == 0 {
            return Err(forge_error("invalid review reference"));
        }
        let account = self.issue_account(kind).await?;
        let (method, path, payload) = merge_request(kind, slug, number);
        ForgeHttp::new(&self.client, &account)
            .update(method, &path, &payload)
            .await
            .map(|_| ())
    }
}

/// What the task contributes to a new pull/merge request.
pub(crate) struct NewReview<'a> {
    pub(crate) title: &'a str,
    pub(crate) body: &'a str,
    pub(crate) head: &'a str,
    pub(crate) base: &'a str,
}

/// The request the forge created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CreatedReview {
    pub(crate) number: u64,
    pub(crate) url: String,
}

impl ForgeService {
    /// Opens a pull request (GitHub) or merge request (GitLab) for an already pushed branch.
    pub(crate) async fn create_review(
        &self,
        kind: ForgeKind,
        slug: &str,
        review: &NewReview<'_>,
    ) -> Result<CreatedReview, PluginError> {
        if !valid_project(slug) || review.title.trim().is_empty() || review.head.is_empty() {
            return Err(forge_error("invalid review request"));
        }
        let account = self.issue_account(kind).await?;
        let (path, payload, number_key, url_key) = create_request(kind, slug, review);
        let created = ForgeHttp::new(&self.client, &account)
            .post_reporting(&path, &payload)
            .await?;
        let url = created.get(url_key).and_then(Value::as_str);
        let number = created.get(number_key).and_then(Value::as_u64);
        match (url, number) {
            (Some(url), Some(number)) => Ok(CreatedReview {
                number,
                url: url.to_string(),
            }),
            _ => Err(forge_error("invalid forge response")),
        }
    }
}

/// GitHub creates with `POST /pulls`; GitLab with `POST /merge_requests`. The last two values name the
/// response fields holding the number and the web URL.
fn create_request(
    kind: ForgeKind,
    slug: &str,
    review: &NewReview<'_>,
) -> (String, Value, &'static str, &'static str) {
    match kind {
        ForgeKind::GitHub => (
            format!("/repos/{slug}/pulls"),
            json!({
                "title": review.title,
                "body": review.body,
                "head": review.head,
                "base": review.base,
            }),
            "number",
            "html_url",
        ),
        ForgeKind::GitLab => (
            format!("/projects/{}/merge_requests", encode_path(slug)),
            json!({
                "title": review.title,
                "description": review.body,
                "source_branch": review.head,
                "target_branch": review.base,
            }),
            "iid",
            "web_url",
        ),
    }
}

/// GitHub merges a pull request with `PUT /pulls/{n}/merge`; GitLab with `PUT /merge_requests/{iid}/merge`.
fn merge_request(kind: ForgeKind, slug: &str, number: u64) -> (Method, String, Value) {
    match kind {
        ForgeKind::GitHub => (
            Method::PUT,
            format!("/repos/{slug}/pulls/{number}/merge"),
            json!({}),
        ),
        ForgeKind::GitLab => (
            Method::PUT,
            format!(
                "/projects/{}/merge_requests/{number}/merge",
                encode_path(slug)
            ),
            json!({}),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_requests_use_each_forges_path() {
        let (method, path, _) = merge_request(ForgeKind::GitHub, "owner/repo", 8);
        assert_eq!(method, Method::PUT);
        assert_eq!(path, "/repos/owner/repo/pulls/8/merge");
        let (method, path, _) = merge_request(ForgeKind::GitLab, "group/repo", 3);
        assert_eq!(method, Method::PUT);
        assert_eq!(path, "/projects/group%2Frepo/merge_requests/3/merge");
    }
}
