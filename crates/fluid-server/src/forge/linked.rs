//! Requests linked to a task, with the CI checks of each. Linking and aggregation are pure
//! (`fluid_core`); this module only reads the forge repository and its commit checks.

use std::collections::{BTreeMap, HashMap, hash_map::Entry};

use fluid_core::{
    ChecksState, ForgeCheck, ForgeKind, LinkedPullRequest, PluginError, Task, linked_candidates,
    merge_check_states,
};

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
            let conflicting =
                github::is_conflicting(&self.client, &account, slug, candidate.number).await?;
            let mut pr = LinkedPullRequest::from_candidate(candidate, checks);
            pr.conflicting = conflicting;
            linked.push(pr);
        }
        Ok(linked)
    }

    /// Aggregated CI state of every visible task, for the board's icons (#122). The repository is
    /// listed once and one commit's checks are read once, even when several tasks share it. Tasks
    /// without a linked request are absent from the answer; a failed read fails the whole batch.
    pub(crate) async fn linked_check_states(
        &self,
        slug: &str,
        tasks: &[Task],
    ) -> Result<BTreeMap<String, ChecksState>, PluginError> {
        if tasks.is_empty() {
            return Ok(BTreeMap::new());
        }
        let account = self.issue_account(ForgeKind::GitHub).await?;
        let candidates = github::repo_candidates(&self.client, &account, slug).await?;
        let mut checks_by_sha: HashMap<String, Vec<ForgeCheck>> = HashMap::new();
        let mut states = BTreeMap::new();
        for task in tasks {
            let mut linked_states = Vec::new();
            for candidate in linked_candidates(task, &candidates) {
                let checks = match checks_by_sha.entry(candidate.head_sha.clone()) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) => {
                        let checks = github::commit_checks(
                            &self.client,
                            &account,
                            slug,
                            &candidate.head_sha,
                        )
                        .await?;
                        entry.insert(checks)
                    }
                };
                linked_states.push(fluid_core::aggregate_checks(checks));
            }
            if !linked_states.is_empty() {
                states.insert(task.key.clone(), merge_check_states(linked_states));
            }
        }
        Ok(states)
    }
}
