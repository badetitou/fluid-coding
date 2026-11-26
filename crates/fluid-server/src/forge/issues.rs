//! Issue snapshots and creation for the active repository.

use fluid_core::{ForgeAuthMethod, ForgeKind, PluginError};
use serde_json::{Value, json};

use super::{
    ForgeService, StoredAccount, forge_error,
    http::{ForgeHttp, encode_path},
};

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

    async fn issue_account(&self, kind: ForgeKind) -> Result<StoredAccount, PluginError> {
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
