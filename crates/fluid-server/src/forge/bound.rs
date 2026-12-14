//! One forge plugin, bound to the kernel's account store for a request. Every method looks up the
//! credentials it needs, lends them to the plugin for that one call and returns the plugin's typed
//! answer. Nothing here knows which provider the plugin speaks for.

use std::{collections::BTreeMap, sync::Arc};

use fluid_core::{
    ChecksState, CreatedReview, ForgeError, ForgeKind, ForgeOperation, ForgePort,
    ForgeReviewDetail, ForgeReviewState, ForgeReviewSummary, LinkedPullRequest, NewIssue,
    NewReview, Task,
};
use serde_json::Value;

use super::{ForgeService, UNKNOWN_REVIEW, forge_error};

pub(crate) struct BoundForge<'a> {
    pub(super) service: &'a ForgeService,
    pub(super) plugin: Arc<dyn ForgePort>,
}

impl std::fmt::Debug for BoundForge<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("BoundForge")
            .field("plugin", &self.plugin.manifest().id)
            .finish()
    }
}

impl<'a> BoundForge<'a> {
    pub(crate) fn new(service: &'a ForgeService, plugin: Arc<dyn ForgePort>) -> Self {
        Self { service, plugin }
    }

    pub(crate) fn kind(&self) -> ForgeKind {
        self.plugin.kind()
    }

    pub(crate) fn supports(&self, operation: ForgeOperation) -> bool {
        self.plugin.supports(operation)
    }

    /// The plugin's display name, for messages that name the provider.
    pub(crate) fn label(&self) -> String {
        self.plugin.manifest().label
    }

    pub(crate) fn issue_task(&self, slug: &str, issue: &Value) -> Option<Task> {
        self.plugin.issue_task(slug, issue)
    }

    pub(crate) async fn list_reviews(
        &self,
        account_id: &str,
        state: Option<ForgeReviewState>,
    ) -> Result<Vec<ForgeReviewSummary>, ForgeError> {
        let credentials = self.service.credentials_of(account_id).await?;
        let mut reviews = self.plugin.list_reviews(&credentials, state).await?;
        if let Some(state) = state {
            reviews.retain(|review| review.state == state);
        }
        reviews.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(reviews)
    }

    pub(crate) async fn get_review(
        &self,
        account_id: &str,
        id: &str,
    ) -> Result<ForgeReviewDetail, ForgeError> {
        let credentials = self.service.credentials_of(account_id).await?;
        let detail = self.plugin.get_review(&credentials, id).await?;
        if detail.summary.id != id {
            return Err(forge_error(UNKNOWN_REVIEW).into());
        }
        Ok(detail)
    }

    pub(crate) async fn open_reviews(
        &self,
        slug: &str,
    ) -> Result<Vec<ForgeReviewSummary>, ForgeError> {
        let credentials = self.service.credentials_for(self.kind()).await?;
        self.plugin.open_reviews(&credentials, slug).await
    }

    pub(crate) async fn create_review(
        &self,
        slug: &str,
        review: &NewReview,
    ) -> Result<CreatedReview, ForgeError> {
        let credentials = self.service.credentials_for(self.kind()).await?;
        self.plugin.create_review(&credentials, slug, review).await
    }

    pub(crate) async fn merge_review(&self, slug: &str, number: u64) -> Result<(), ForgeError> {
        let credentials = self.service.credentials_for(self.kind()).await?;
        self.plugin.merge_review(&credentials, slug, number).await
    }

    pub(crate) async fn retarget_review(
        &self,
        slug: &str,
        number: u64,
        base: &str,
    ) -> Result<(), ForgeError> {
        let credentials = self.service.credentials_for(self.kind()).await?;
        self.plugin
            .retarget_review(&credentials, slug, number, base)
            .await
    }

    pub(crate) async fn linked_pull_requests(
        &self,
        slug: &str,
        task: &Task,
    ) -> Result<Vec<LinkedPullRequest>, ForgeError> {
        let credentials = self.service.credentials_for(self.kind()).await?;
        self.plugin
            .linked_pull_requests(&credentials, slug, task)
            .await
    }

    pub(crate) async fn linked_check_states(
        &self,
        slug: &str,
        tasks: &[Task],
    ) -> Result<BTreeMap<String, ChecksState>, ForgeError> {
        let credentials = self.service.credentials_for(self.kind()).await?;
        self.plugin
            .linked_check_states(&credentials, slug, tasks)
            .await
    }

    pub(crate) async fn list_issues(&self, slug: &str) -> Result<Vec<Value>, ForgeError> {
        let credentials = self.service.credentials_for(self.kind()).await?;
        self.plugin.list_issues(&credentials, slug).await
    }

    pub(crate) async fn create_issue(
        &self,
        slug: &str,
        issue: &NewIssue,
    ) -> Result<Value, ForgeError> {
        let credentials = self.service.credentials_for(self.kind()).await?;
        self.plugin.create_issue(&credentials, slug, issue).await
    }

    pub(crate) async fn link_sub_issue(
        &self,
        slug: &str,
        parent_number: u64,
        child_id: u64,
    ) -> Result<(), ForgeError> {
        let credentials = self.service.credentials_for(self.kind()).await?;
        self.plugin
            .link_sub_issue(&credentials, slug, parent_number, child_id)
            .await
    }

    pub(crate) async fn close_issue(&self, slug: &str, number: u64) -> Result<(), ForgeError> {
        let credentials = self.service.credentials_for(self.kind()).await?;
        self.plugin.close_issue(&credentials, slug, number).await
    }
}
