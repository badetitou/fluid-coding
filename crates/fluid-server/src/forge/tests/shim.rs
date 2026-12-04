//! Test entry points that drive the kernel through its built-in plugins, the same path a route
//! takes with the registry's plugin. Kept out of production code: routes resolve the plugin from
//! the registry snapshot instead.

use std::collections::BTreeMap;

use fluid_core::{
    ChecksState, CreatedReview, ForgeError, ForgeKind, ForgeRequest, ForgeResponse,
    LinkedPullRequest, NewIssue, NewReview, PluginError, Task,
};
use serde_json::Value;

use crate::forge::{
    BoundForge, DevicePoll, DeviceStart, ForgeService,
    select::{Chosen, fetch_in},
};

fn plain(error: ForgeError) -> PluginError {
    match error {
        ForgeError::Failed(error) => error,
        other => PluginError::new("forge", other.message()),
    }
}

impl ForgeService {
    pub(crate) fn builtin(&self, kind: ForgeKind) -> BoundForge<'_> {
        let plugin = self
            .builtin
            .iter()
            .find(|plugin| plugin.kind() == kind)
            .cloned()
            .expect("both built-in forge plugins exist");
        BoundForge::new(self, plugin)
    }

    pub(crate) async fn fetch(&self, request: &ForgeRequest) -> Result<ForgeResponse, PluginError> {
        let (registry, _) = crate::plugin_registry::builtin_registry(Some(self.plugins()), None);
        fetch_in(self, &registry, request, &Chosen::new())
            .await
            .map_err(plain)
    }

    pub(crate) async fn create_issue(
        &self,
        kind: ForgeKind,
        slug: &str,
        title: &str,
        body: &str,
        labels: &[String],
    ) -> Result<Value, PluginError> {
        let issue = NewIssue {
            title: title.into(),
            body: body.into(),
            labels: labels.to_vec(),
        };
        self.builtin(kind)
            .create_issue(slug, &issue)
            .await
            .map_err(plain)
    }

    pub(crate) async fn link_sub_issue(
        &self,
        kind: ForgeKind,
        slug: &str,
        parent_number: u64,
        child_id: u64,
    ) -> Result<(), PluginError> {
        self.builtin(kind)
            .link_sub_issue(slug, parent_number, child_id)
            .await
            .map_err(plain)
    }

    pub(crate) async fn close_issue(
        &self,
        kind: ForgeKind,
        slug: &str,
        number: u64,
    ) -> Result<(), PluginError> {
        self.builtin(kind)
            .close_issue(slug, number)
            .await
            .map_err(plain)
    }

    pub(crate) async fn create_review(
        &self,
        kind: ForgeKind,
        slug: &str,
        review: &NewReview,
    ) -> Result<CreatedReview, PluginError> {
        self.builtin(kind)
            .create_review(slug, review)
            .await
            .map_err(plain)
    }

    pub(crate) async fn linked_pull_requests(
        &self,
        slug: &str,
        task: &Task,
    ) -> Result<Vec<LinkedPullRequest>, PluginError> {
        self.builtin(ForgeKind::GitHub)
            .linked_pull_requests(slug, task)
            .await
            .map_err(plain)
    }

    pub(crate) async fn linked_check_states(
        &self,
        slug: &str,
        tasks: &[Task],
    ) -> Result<BTreeMap<String, ChecksState>, PluginError> {
        self.builtin(ForgeKind::GitHub)
            .linked_check_states(slug, tasks)
            .await
            .map_err(plain)
    }

    pub(crate) async fn github_issues(&self, slug: &str) -> Result<Vec<Value>, PluginError> {
        self.builtin(ForgeKind::GitHub)
            .list_issues(slug)
            .await
            .map_err(plain)
    }

    pub(crate) async fn gitlab_issues(&self, slug: &str) -> Result<Vec<Value>, PluginError> {
        self.builtin(ForgeKind::GitLab)
            .list_issues(slug)
            .await
            .map_err(plain)
    }

    pub(crate) async fn start_github_device(&self) -> Result<DeviceStart, PluginError> {
        self.builtin(ForgeKind::GitHub)
            .device_start()
            .await
            .map_err(plain)
    }

    pub(crate) async fn poll_github_device(&self, id: &str) -> Result<DevicePoll, PluginError> {
        self.builtin(ForgeKind::GitHub)
            .device_poll(id)
            .await
            .map_err(plain)
    }

    pub(crate) async fn start_gitlab_device(&self) -> Result<DeviceStart, PluginError> {
        self.builtin(ForgeKind::GitLab)
            .device_start()
            .await
            .map_err(plain)
    }

    pub(crate) async fn poll_gitlab_device(&self, id: &str) -> Result<DevicePoll, PluginError> {
        self.builtin(ForgeKind::GitLab)
            .device_poll(id)
            .await
            .map_err(plain)
    }
}
