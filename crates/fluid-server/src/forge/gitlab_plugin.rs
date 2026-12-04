//! The built-in `forge:gitlab` plugin (ADR-0064 R4d): GitLab behind `ForgePort`. Linked-request
//! checks and native sub-issues are not offered; those operations answer `Unsupported`.

use fluid_core::{
    CreatedReview, DeviceGrant, DeviceStep, ForgeCredentials, ForgeFuture, ForgeKind,
    ForgeOperation, ForgePort, ForgeReviewDetail, ForgeReviewState, ForgeReviewSummary, NewIssue,
    NewReview, PluginManifest, Task, forge_manifest,
};
use reqwest::Client;
use serde_json::Value;

use super::{
    forge_error, gitlab, gitlab_device, gitlab_device::GitLabOAuth, gitlab_write,
    http::parse_review_id,
};

pub(crate) struct GitLabForge {
    client: Client,
    oauth: Option<GitLabOAuth>,
}

impl GitLabForge {
    pub(crate) fn new(client: Client, oauth: Option<GitLabOAuth>) -> Self {
        Self { client, oauth }
    }

    fn oauth(&self) -> Result<&GitLabOAuth, fluid_core::PluginError> {
        self.oauth
            .as_ref()
            .ok_or_else(|| forge_error("GitLab sign-in is not configured for this build"))
    }
}

impl ForgePort for GitLabForge {
    fn manifest(&self) -> PluginManifest {
        forge_manifest(ForgeKind::GitLab)
    }

    fn kind(&self) -> ForgeKind {
        ForgeKind::GitLab
    }

    fn supports(&self, operation: ForgeOperation) -> bool {
        !matches!(
            operation,
            ForgeOperation::LinkedReviews | ForgeOperation::LinkSubIssue
        )
    }

    fn repository_slug(&self, remote: &str) -> Option<String> {
        fluid_core::gitlab_slug(remote)
    }

    fn issue_task(&self, slug: &str, issue: &Value) -> Option<Task> {
        fluid_core::gitlab_issue_task(slug, issue)
    }

    fn list_reviews<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        _state: Option<ForgeReviewState>,
    ) -> ForgeFuture<'a, Vec<ForgeReviewSummary>> {
        Box::pin(async move { Ok(gitlab::list_reviews(&self.client, credentials).await?) })
    }

    fn get_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        id: &'a str,
    ) -> ForgeFuture<'a, ForgeReviewDetail> {
        Box::pin(async move {
            let (project, number) = parse_review_id(ForgeKind::GitLab, id)?;
            Ok(gitlab::get_review(&self.client, credentials, &project, number).await?)
        })
    }

    fn open_reviews<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
    ) -> ForgeFuture<'a, Vec<ForgeReviewSummary>> {
        Box::pin(async move { Ok(gitlab::open_reviews(&self.client, credentials, slug).await?) })
    }

    fn create_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        review: &'a NewReview,
    ) -> ForgeFuture<'a, CreatedReview> {
        Box::pin(async move {
            Ok(gitlab_write::create_review(&self.client, credentials, slug, review).await?)
        })
    }

    fn merge_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        number: u64,
    ) -> ForgeFuture<'a, ()> {
        Box::pin(async move {
            Ok(gitlab_write::merge_review(&self.client, credentials, slug, number).await?)
        })
    }

    fn list_issues<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
    ) -> ForgeFuture<'a, Vec<Value>> {
        Box::pin(
            async move { Ok(gitlab_write::list_issues(&self.client, credentials, slug).await?) },
        )
    }

    fn create_issue<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        issue: &'a NewIssue,
    ) -> ForgeFuture<'a, Value> {
        Box::pin(async move {
            Ok(gitlab_write::create_issue(&self.client, credentials, slug, issue).await?)
        })
    }

    fn close_issue<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        number: u64,
    ) -> ForgeFuture<'a, ()> {
        Box::pin(async move {
            Ok(gitlab_write::close_issue(&self.client, credentials, slug, number).await?)
        })
    }

    fn device_start(&self) -> ForgeFuture<'_, DeviceGrant> {
        Box::pin(async move { Ok(gitlab_device::start(&self.client, self.oauth()?).await?) })
    }

    fn device_poll<'a>(&'a self, device_code: &'a str) -> ForgeFuture<'a, DeviceStep> {
        Box::pin(
            async move { Ok(gitlab_device::poll(&self.client, self.oauth()?, device_code).await?) },
        )
    }
}
