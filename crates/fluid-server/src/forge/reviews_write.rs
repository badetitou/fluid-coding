//! Writes to pull/merge requests of the active repository. Only merging is written here (#98): a
//! task dropped on the Done column merges its open request. A refused merge is an error, never a
//! silent success.

use fluid_core::{ForgeKind, PluginError};
use reqwest::Method;
use serde_json::{Value, json};

use super::{
    ForgeService, forge_error,
    http::{ForgeHttp, encode_path, valid_project},
};

impl ForgeService {
    /// Merges one open pull/merge request (`number` in the repository `slug`) with the connected
    /// account of that forge.
    pub(crate) async fn merge_review(
        &self,
        kind: ForgeKind,
        slug: &str,
        number: u64,
    ) -> Result<(), PluginError> {
        if !valid_project(slug) || number == 0 {
            return Err(forge_error("invalid review reference"));
        }
        let account = self.issue_account(kind).await?;
        let (method, path, payload) = merge_request(kind, slug, number);
        ForgeHttp::new(&self.client, &account)
            .update(method, &path, &payload)
            .await
            .map(|_| ())
    }
}

/// GitHub merges a pull request with `PUT /pulls/{n}/merge`; GitLab with `PUT /merge_requests/{iid}/merge`.
fn merge_request(kind: ForgeKind, slug: &str, number: u64) -> (Method, String, Value) {
    match kind {
        ForgeKind::GitHub => (
            Method::PUT,
            format!("/repos/{slug}/pulls/{number}/merge"),
            json!({}),
        ),
        ForgeKind::GitLab => (
            Method::PUT,
            format!(
                "/projects/{}/merge_requests/{number}/merge",
                encode_path(slug)
            ),
            json!({}),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_requests_use_each_forges_path() {
        let (method, path, _) = merge_request(ForgeKind::GitHub, "owner/repo", 8);
        assert_eq!(method, Method::PUT);
        assert_eq!(path, "/repos/owner/repo/pulls/8/merge");
        let (method, path, _) = merge_request(ForgeKind::GitLab, "group/repo", 3);
        assert_eq!(method, Method::PUT);
        assert_eq!(path, "/projects/group%2Frepo/merge_requests/3/merge");
    }
}
