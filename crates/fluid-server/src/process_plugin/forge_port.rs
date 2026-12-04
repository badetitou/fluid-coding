//! `ForgePort` for `ProcessForge`: each operation is one `forge/<operation>` call.

use std::collections::BTreeMap;

use fluid_core::{
    ChecksState, CreatedReview, DeviceGrant, DeviceStep, ForgeCredentials, ForgeFuture, ForgeKind,
    ForgeOperation, ForgePort, ForgeReviewDetail, ForgeReviewState, ForgeReviewSummary,
    LinkedPullRequest, NewIssue, NewReview, PluginManifest, Task,
};
use serde_json::{Value, json};

use super::{
    forge::{ProcessForge, capability},
    forge_wire::{self as wire, CreatedReviewWire, DeviceGrantWire, DeviceStepWire},
};

impl ForgePort for ProcessForge {
    fn manifest(&self) -> PluginManifest {
        self.manifest.clone()
    }

    fn kind(&self) -> ForgeKind {
        self.kind
    }

    fn supports(&self, operation: ForgeOperation) -> bool {
        let wanted = capability(operation);
        self.manifest.capabilities.iter().any(|name| name == wanted)
    }

    fn repository_slug(&self, remote: &str) -> Option<String> {
        wire::slug_on_host(remote, self.host.as_deref()?)
    }

    /// A process forge hands issues over as the forge's own JSON; turning one into a board task is
    /// the kernel's pure mapping for GitHub and GitLab, which a process plugin does not share.
    fn issue_task(&self, _slug: &str, _issue: &Value) -> Option<Task> {
        None
    }

    fn list_reviews<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        state: Option<ForgeReviewState>,
    ) -> ForgeFuture<'a, Vec<ForgeReviewSummary>> {
        let params = json!({ "state": state });
        Box::pin(self.rpc(
            ForgeOperation::ListReviews,
            "forge/listReviews",
            Some(credentials),
            params,
            &[],
        ))
    }

    fn get_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        id: &'a str,
    ) -> ForgeFuture<'a, ForgeReviewDetail> {
        Box::pin(self.rpc(
            ForgeOperation::GetReview,
            "forge/getReview",
            Some(credentials),
            json!({ "id": id }),
            &[],
        ))
    }

    fn open_reviews<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
    ) -> ForgeFuture<'a, Vec<ForgeReviewSummary>> {
        Box::pin(self.rpc(
            ForgeOperation::OpenReviews,
            "forge/openReviews",
            Some(credentials),
            json!({ "slug": slug }),
            &[],
        ))
    }

    fn create_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        review: &'a NewReview,
    ) -> ForgeFuture<'a, CreatedReview> {
        let params = json!({ "slug": slug, "review": wire::new_review(review) });
        Box::pin(async move {
            let created: CreatedReviewWire = self
                .rpc(
                    ForgeOperation::CreateReview,
                    "forge/createReview",
                    Some(credentials),
                    params,
                    &[],
                )
                .await?;
            Ok(created.into())
        })
    }

    fn merge_review<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        number: u64,
    ) -> ForgeFuture<'a, ()> {
        let params = json!({ "slug": slug, "number": number });
        Box::pin(self.rpc_unit(
            ForgeOperation::MergeReview,
            "forge/mergeReview",
            credentials,
            params,
        ))
    }

    fn linked_pull_requests<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        task: &'a Task,
    ) -> ForgeFuture<'a, Vec<LinkedPullRequest>> {
        Box::pin(self.rpc(
            ForgeOperation::LinkedReviews,
            "forge/linkedPullRequests",
            Some(credentials),
            json!({ "slug": slug, "task": task }),
            &[],
        ))
    }

    fn linked_check_states<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        tasks: &'a [Task],
    ) -> ForgeFuture<'a, BTreeMap<String, ChecksState>> {
        Box::pin(self.rpc(
            ForgeOperation::LinkedReviews,
            "forge/linkedCheckStates",
            Some(credentials),
            json!({ "slug": slug, "tasks": tasks }),
            &[],
        ))
    }

    fn list_issues<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
    ) -> ForgeFuture<'a, Vec<Value>> {
        Box::pin(self.rpc(
            ForgeOperation::ListIssues,
            "forge/listIssues",
            Some(credentials),
            json!({ "slug": slug }),
            &[],
        ))
    }

    fn create_issue<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        issue: &'a NewIssue,
    ) -> ForgeFuture<'a, Value> {
        Box::pin(self.rpc(
            ForgeOperation::CreateIssue,
            "forge/createIssue",
            Some(credentials),
            json!({ "slug": slug, "issue": wire::new_issue(issue) }),
            &[],
        ))
    }

    fn link_sub_issue<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        parent_number: u64,
        child_id: u64,
    ) -> ForgeFuture<'a, ()> {
        let params = json!({ "slug": slug, "parentNumber": parent_number, "childId": child_id });
        Box::pin(self.rpc_unit(
            ForgeOperation::LinkSubIssue,
            "forge/linkSubIssue",
            credentials,
            params,
        ))
    }

    fn close_issue<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        slug: &'a str,
        number: u64,
    ) -> ForgeFuture<'a, ()> {
        let params = json!({ "slug": slug, "number": number });
        Box::pin(self.rpc_unit(
            ForgeOperation::CloseIssue,
            "forge/closeIssue",
            credentials,
            params,
        ))
    }

    fn device_start(&self) -> ForgeFuture<'_, DeviceGrant> {
        Box::pin(async move {
            let grant: DeviceGrantWire = self
                .rpc(
                    ForgeOperation::DeviceSignIn,
                    "forge/deviceStart",
                    None,
                    json!({}),
                    &[],
                )
                .await?;
            Ok(grant.into())
        })
    }

    fn device_poll<'a>(&'a self, device_code: &'a str) -> ForgeFuture<'a, DeviceStep> {
        Box::pin(async move {
            let step: DeviceStepWire = self
                .rpc(
                    ForgeOperation::DeviceSignIn,
                    "forge/devicePoll",
                    None,
                    json!({ "deviceCode": device_code }),
                    &[device_code],
                )
                .await?;
            Ok(step.into())
        })
    }
}
