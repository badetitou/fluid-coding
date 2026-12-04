//! Pull requests linked to board tasks, with their CI checks. GitHub only: a task's request is found
//! by its branch or its body, and checks are read once per head commit.

use std::collections::{BTreeMap, HashMap, hash_map::Entry};

use fluid_core::{
    ChecksState, ForgeCheck, ForgeCredentials, LinkedPullRequest, PluginError, Task,
    linked_candidates, merge_check_states,
};
use reqwest::Client;

use super::github;

pub(super) async fn linked_pull_requests(
    client: &Client,
    account: &ForgeCredentials,
    slug: &str,
    task: &Task,
) -> Result<Vec<LinkedPullRequest>, PluginError> {
    let candidates = github::repo_candidates(client, account, slug).await?;
    let mut linked = Vec::new();
    for candidate in linked_candidates(task, &candidates) {
        let checks = github::commit_checks(client, account, slug, &candidate.head_sha).await?;
        let conflicting = github::is_conflicting(client, account, slug, candidate.number).await?;
        let mut pr = LinkedPullRequest::from_candidate(candidate, checks);
        pr.conflicting = conflicting;
        linked.push(pr);
    }
    Ok(linked)
}

pub(super) async fn linked_check_states(
    client: &Client,
    account: &ForgeCredentials,
    slug: &str,
    tasks: &[Task],
) -> Result<BTreeMap<String, ChecksState>, PluginError> {
    if tasks.is_empty() {
        return Ok(BTreeMap::new());
    }
    let candidates = github::repo_candidates(client, account, slug).await?;
    let mut checks_by_sha: HashMap<String, Vec<ForgeCheck>> = HashMap::new();
    let mut states = BTreeMap::new();
    for task in tasks {
        let mut linked_states = Vec::new();
        for candidate in linked_candidates(task, &candidates) {
            let checks = match checks_by_sha.entry(candidate.head_sha.clone()) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let checks =
                        github::commit_checks(client, account, slug, &candidate.head_sha).await?;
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
