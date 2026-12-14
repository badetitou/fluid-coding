//! The built-in `forge:github` plugin (ADR-0064 R4d): GitHub behind `ForgePort`. It holds an HTTP
//! client and the OAuth app, never an account: each call receives one account's credentials.

use fluid_core::{
    ChecksState, CreatedReview, DeviceGrant, DeviceStep, ForgeCredentials, ForgeFuture, ForgeKind,
    ForgePort, ForgeReviewDetail, ForgeReviewState, ForgeReviewSummary, LinkedPullRequest,
    NewIssue, NewReview, PluginManifest, Task, forge_manifest,
};
use reqwest::Client;
use serde_json::Value;
use std::collections::BTreeMap;

use super::{
    forge_error, github, github_device, github_device::GitHubOAuth, github_linked, github_write,
    http::parse_review_id,
};

pub(crate) struct GitHubForge {
    client: Client,
    oauth: Option<GitHubOAuth>,
}

impl GitHubForge {
    pub(crate) fn new(client: Client, oauth: Option<GitHubOAuth>) -> Self {
        Self { client, oauth }
    }

    fn oauth(&self) -> Result<&GitHubOAuth, fluid_core::PluginError> {
        self.oauth
            .as_ref()
            .ok_or_else(|| forge_error("GitHub sign-in is not configured for this build"))
    }
}

impl ForgePort for GitHubForge {
    fn manifest(&self) -> PluginManifest {
        forge_manifest(ForgeKind::GitHub)
    }

    fn kind(&self) -> ForgeKind {
        ForgeKind::GitHub
    }

    fn repository_slug(&self, remote: &str) -> Option<String> {
        fluid_core::github_slug(remote)
    }

    fn issue_task(&self, slug: &str, issue: &Value) -> Option<Task> {
        fluid_core::github_issue_task(slug, issue)
    }

    fn list_reviews<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        _state: Option<ForgeReviewState>,
    ) -> ForgeFuture<'a, Vec<ForgeReviewSummary>> {
        Box::pin(async move { Ok(github::list_reviews(&self.client, credentials).await?) })
    }

    fn get_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        id: &'a str,
    ) -> ForgeFuture<'a, ForgeReviewDetail> {
        Box::pin(async move {
            let (project, number) = parse_review_id(ForgeKind::GitHub, id)?;
            Ok(github::get_review(&self.client, credentials, &project, number).await?)
        })
    }

    fn open_reviews<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
    ) -> ForgeFuture<'a, Vec<ForgeReviewSummary>> {
        Box::pin(async move { Ok(github::open_reviews(&self.client, credentials, slug).await?) })
    }

    fn create_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        review: &'a NewReview,
    ) -> ForgeFuture<'a, CreatedReview> {
        Box::pin(async move {
            Ok(github_write::create_review(&self.client, credentials, slug, review).await?)
        })
    }

    fn merge_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        number: u64,
    ) -> ForgeFuture<'a, ()> {
        Box::pin(async move {
            Ok(github_write::merge_review(&self.client, credentials, slug, number).await?)
        })
    }

    fn retarget_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        number: u64,
        base: &'a str,
    ) -> ForgeFuture<'a, ()> {
        Box::pin(async move {
            Ok(
                github_write::retarget_review(&self.client, credentials, slug, number, base)
                    .await?,
            )
        })
    }

    fn linked_pull_requests<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        task: &'a Task,
    ) -> ForgeFuture<'a, Vec<LinkedPullRequest>> {
        Box::pin(async move {
            Ok(github_linked::linked_pull_requests(&self.client, credentials, slug, task).await?)
        })
    }

    fn linked_check_states<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        tasks: &'a [Task],
    ) -> ForgeFuture<'a, BTreeMap<String, ChecksState>> {
        Box::pin(async move {
            Ok(github_linked::linked_check_states(&self.client, credentials, slug, tasks).await?)
        })
    }

    fn list_issues<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
    ) -> ForgeFuture<'a, Vec<Value>> {
        Box::pin(
            async move { Ok(github_write::list_issues(&self.client, credentials, slug).await?) },
        )
    }

    fn create_issue<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        issue: &'a NewIssue,
    ) -> ForgeFuture<'a, Value> {
        Box::pin(async move {
            Ok(github_write::create_issue(&self.client, credentials, slug, issue).await?)
        })
    }

    fn link_sub_issue<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        parent_number: u64,
        child_id: u64,
    ) -> ForgeFuture<'a, ()> {
        Box::pin(async move {
            Ok(github_write::link_sub_issue(
                &self.client,
                credentials,
                slug,
                parent_number,
                child_id,
            )
            .await?)
        })
    }

    fn close_issue<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        number: u64,
    ) -> ForgeFuture<'a, ()> {
        Box::pin(async move {
            Ok(github_write::close_issue(&self.client, credentials, slug, number).await?)
        })
    }

    fn device_start(&self) -> ForgeFuture<'_, DeviceGrant> {
        Box::pin(async move { Ok(github_device::start(&self.client, self.oauth()?).await?) })
    }

    fn device_poll<'a>(&'a self, device_code: &'a str) -> ForgeFuture<'a, DeviceStep> {
        Box::pin(
            async move { Ok(github_device::poll(&self.client, self.oauth()?, device_code).await?) },
        )
    }
}
