//! Requests linked to a task, with the CI checks of each. Linking and aggregation are pure
//! (`fluid_core`); this module only reads the forge repository and its commit checks.

use fluid_core::{ForgeKind, LinkedPullRequest, PluginError, Task, linked_candidates};

use super::{ForgeService, github};

impl ForgeService {
    /// Requests of one GitHub repository that belong to `task`, each with its checks. Any failed
    /// read fails the whole list so the panel shows one visible error, never a partial answer.
    pub(crate) async fn linked_pull_requests(
        &self,
        slug: &str,
        task: &Task,
    ) -> Result<Vec<LinkedPullRequest>, PluginError> {
        let account = self.issue_account(ForgeKind::GitHub).await?;
        let candidates = github::repo_candidates(&self.client, &account, slug).await?;
        let mut linked = Vec::new();
        for candidate in linked_candidates(task, &candidates) {
            let checks =
                github::commit_checks(&self.client, &account, slug, &candidate.head_sha).await?;
            linked.push(LinkedPullRequest::from_candidate(candidate, checks));
        }
        Ok(linked)
    }
}
