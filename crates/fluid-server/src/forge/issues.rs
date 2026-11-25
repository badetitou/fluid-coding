//! Read-only issue snapshots for the active repository.

use fluid_core::{ForgeAuthMethod, ForgeKind, PluginError};
use serde_json::Value;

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
}
