//! Issue snapshots and creation for the active repository.

use fluid_core::{ForgeAuthMethod, ForgeKind, ForgeReviewSummary, PluginError};
use serde_json::{Value, json};

use super::{
    ForgeService, StoredAccount, forge_error,
    http::{ForgeHttp, encode_path, valid_project},
};
use reqwest::Method;

impl ForgeService {
    pub(crate) async fn has_account(&self, kind: ForgeKind) -> bool {
        self.accounts.read().await.values().any(|entry| {
            entry.public.kind == kind
                && matches!(
                    entry.public.auth_method,
                    ForgeAuthMethod::Pat | ForgeAuthMethod::OAuthDevice
                )
        })
    }

    pub(super) async fn issue_account(
        &self,
        kind: ForgeKind,
    ) -> Result<StoredAccount, PluginError> {
        self.accounts
            .read()
            .await
            .values()
            .find(|entry| entry.public.kind == kind)
            .cloned()
            .ok_or_else(|| forge_error("no matching forge account is connected"))
    }

    pub(crate) async fn github_issues(&self, slug: &str) -> Result<Vec<Value>, PluginError> {
        self.issue_values(
            ForgeKind::GitHub,
            &format!("/repos/{slug}/issues?state=open&per_page=100"),
        )
        .await
    }

    /// Open pull/merge requests of one repository, read with the connected account of that forge.
    pub(crate) async fn open_reviews(
        &self,
        kind: ForgeKind,
        slug: &str,
    ) -> Result<Vec<ForgeReviewSummary>, PluginError> {
        let account = self.issue_account(kind).await?;
        match kind {
            ForgeKind::GitHub => super::github::open_reviews(&self.client, &account, slug).await,
            ForgeKind::GitLab => super::gitlab::open_reviews(&self.client, &account, slug).await,
        }
    }

    pub(crate) async fn gitlab_issues(&self, slug: &str) -> Result<Vec<Value>, PluginError> {
        self.issue_values(
            ForgeKind::GitLab,
            &format!(
                "/projects/{}/issues?state=opened&per_page=100",
                encode_path(slug)
            ),
        )
        .await
    }

    async fn issue_values(&self, kind: ForgeKind, path: &str) -> Result<Vec<Value>, PluginError> {
        let account = self.issue_account(kind).await?;
        let value = ForgeHttp::new(&self.client, &account)
            .get(path)
            .await?
            .ok_or_else(|| forge_error("forge repository not found or not accessible"))?;
        value
            .as_array()
            .cloned()
            .ok_or_else(|| forge_error("invalid forge issues response"))
    }

    /// Creates one issue in the active repository and returns the forge's issue JSON so the route can
    /// normalize it into the shared `Task` contract without a second read.
    pub(crate) async fn create_issue(
        &self,
        kind: ForgeKind,
        slug: &str,
        title: &str,
        body: &str,
        labels: &[String],
    ) -> Result<Value, PluginError> {
        let account = self.issue_account(kind).await?;
        let (path, payload) = issue_request(kind, slug, title, body, labels);
        ForgeHttp::new(&self.client, &account)
            .post(&path, &payload)
            .await
    }

    /// Attaches an existing issue to a parent as a native GitHub sub-issue. `child_id` is the issue's
    /// database id (`id` in the REST issue), not its number. GitLab has no such call here yet.
    pub(crate) async fn link_sub_issue(
        &self,
        kind: ForgeKind,
        slug: &str,
        parent_number: u64,
        child_id: u64,
    ) -> Result<(), PluginError> {
        if !valid_project(slug) || parent_number == 0 || child_id == 0 {
            return Err(forge_error("invalid sub-issue reference"));
        }
        let Some((path, payload)) = sub_issue_request(kind, slug, parent_number, child_id) else {
            return Err(forge_error("this forge cannot link sub-issues yet"));
        };
        let account = self.issue_account(kind).await?;
        ForgeHttp::new(&self.client, &account)
            .post(&path, &payload)
            .await
            .map(|_| ())
    }

    /// Closes one issue on the forge. A missing account, an invalid project path or a refused write
    /// is an error, so callers never treat a failed close as done.
    pub(crate) async fn close_issue(
        &self,
        kind: ForgeKind,
        slug: &str,
        number: u64,
    ) -> Result<(), PluginError> {
        if !valid_project(slug) || number == 0 {
            return Err(forge_error("invalid issue reference"));
        }
        let account = self.issue_account(kind).await?;
        let (method, path, payload) = close_request(kind, slug, number);
        ForgeHttp::new(&self.client, &account)
            .update(method, &path, &payload)
            .await
            .map(|_| ())
    }
}

/// GitHub's sub-issue endpoint takes the child's database id. GitLab returns `None`: its parent
/// link is a GraphQL work-item mutation that this client does not send yet.
fn sub_issue_request(
    kind: ForgeKind,
    slug: &str,
    parent_number: u64,
    child_id: u64,
) -> Option<(String, Value)> {
    match kind {
        ForgeKind::GitHub => Some((
            format!("/repos/{slug}/issues/{parent_number}/sub_issues"),
            json!({ "sub_issue_id": child_id }),
        )),
        ForgeKind::GitLab => None,
    }
}

/// GitHub closes with `PATCH {state}`; GitLab with `PUT {state_event}`.
fn close_request(kind: ForgeKind, slug: &str, number: u64) -> (Method, String, Value) {
    match kind {
        ForgeKind::GitHub => (
            Method::PATCH,
            format!("/repos/{slug}/issues/{number}"),
            json!({ "state": "closed" }),
        ),
        ForgeKind::GitLab => (
            Method::PUT,
            format!("/projects/{}/issues/{number}", encode_path(slug)),
            json!({ "state_event": "close" }),
        ),
    }
}

/// GitHub takes a label array; GitLab takes one comma-separated `labels` string.
fn issue_request(
    kind: ForgeKind,
    slug: &str,
    title: &str,
    body: &str,
    labels: &[String],
) -> (String, Value) {
    match kind {
        ForgeKind::GitHub => (
            format!("/repos/{slug}/issues"),
            json!({ "title": title, "body": body, "labels": labels }),
        ),
        ForgeKind::GitLab => (
            format!("/projects/{}/issues", encode_path(slug)),
            json!({ "title": title, "description": body, "labels": labels.join(",") }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_requests_use_each_forges_verb_and_payload() {
        let (method, path, payload) = close_request(ForgeKind::GitHub, "owner/repo", 7);
        assert_eq!(method, Method::PATCH);
        assert_eq!(path, "/repos/owner/repo/issues/7");
        assert_eq!(payload, json!({ "state": "closed" }));
        let (method, path, payload) = close_request(ForgeKind::GitLab, "group/repo", 3);
        assert_eq!(method, Method::PUT);
        assert_eq!(path, "/projects/group%2Frepo/issues/3");
        assert_eq!(payload, json!({ "state_event": "close" }));
    }

    #[test]
    fn sub_issue_requests_post_the_child_database_id_to_github_only() {
        let (path, payload) =
            sub_issue_request(ForgeKind::GitHub, "owner/repo", 135, 6694694221).expect("github");
        assert_eq!(path, "/repos/owner/repo/issues/135/sub_issues");
        assert_eq!(payload, json!({ "sub_issue_id": 6694694221u64 }));
        assert!(sub_issue_request(ForgeKind::GitLab, "group/repo", 3, 9).is_none());
    }

    #[test]
    fn issue_requests_use_each_forges_payload_shape() {
        let labels = vec!["agents".to_string(), "tasks".to_string()];
        let (path, payload) =
            issue_request(ForgeKind::GitHub, "owner/repo", "A task", "Body", &labels);
        assert_eq!(path, "/repos/owner/repo/issues");
        assert_eq!(payload["title"], "A task");
        assert_eq!(payload["body"], "Body");
        assert_eq!(payload["labels"], json!(labels));

        let (path, payload) = issue_request(
            ForgeKind::GitLab,
            "group/sub/repo",
            "A task",
            "Body",
            &labels,
        );
        assert_eq!(path, "/projects/group%2Fsub%2Frepo/issues");
        assert_eq!(payload["description"], "Body");
        assert_eq!(payload["labels"], "agents,tasks");
    }
}
