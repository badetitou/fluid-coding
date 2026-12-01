//! Server-side forge adapter: connected GitHub/GitLab accounts and read-only review access.
//!
//! `fluid_core` owns the wire contract and pure mappings; this module owns the only token-bearing
//! state in the server. Tokens stay in `<home>/forge/tokens` with mode `0600` on Unix and are never
//! part of a `ForgeAccount`, a `ForgeResponse`, a log line or an error message.

mod account_store;
mod client_ids;
mod failure;
mod github;
mod github_account;
pub(crate) mod github_device;
mod gitlab;
pub(crate) mod gitlab_device;
mod http;
mod issues;
mod linked;
mod oauth_account;
mod reviews_write;

#[cfg(test)]
#[path = "tests/mod.rs"]
pub(crate) mod tests;

use std::{
    collections::BTreeMap,
    fmt,
    path::{Path, PathBuf},
    time::Duration,
};

use fluid_core::{
    ForgeAuthMethod, ForgeKind, ForgePort, ForgeRequest, ForgeResponse, ForgeReviewDetail,
    ForgeReviewState, ForgeReviewSummary, PluginError, PluginManifest, forge_manifest,
};
use reqwest::{
    Client,
    header::{HeaderMap, HeaderValue, USER_AGENT},
};
use tokio::sync::RwLock;

use account_store::{StoredAccount, check_account_id, load_accounts, next_account_id};
pub(crate) use http::parse_review_id;
pub(crate) use reviews_write::NewReview;

pub(crate) const UNKNOWN_ACCOUNT: &str = "unknown forge account";
pub(crate) const UNKNOWN_REVIEW: &str = "unknown review";

fn forge_error(message: &str) -> PluginError {
    PluginError::new("forge", message)
}

/// Pure choice of the PR/MR target branch for a local branch. Reviews are already sorted by the
/// adapter; sorting here keeps the choice stable across providers and duplicate accounts.
pub(crate) fn review_target_for_branch(
    reviews: &[ForgeReviewSummary],
    branch: &str,
) -> Option<String> {
    let mut targets: Vec<String> = reviews
        .iter()
        .filter(|review| review.source_branch == branch)
        .map(|review| review.target_branch.clone())
        .collect();
    targets.sort();
    targets.dedup();
    targets.into_iter().next()
}

fn env_or_bundled(name: &str, bundled: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| (!bundled.trim().is_empty()).then(|| bundled.to_string()))
}

/// The forge secret store lives with the other local app state, never inside a project repo.
pub(crate) fn forge_home(workspace: &Path) -> PathBuf {
    let base = std::env::var_os("FLUID_CODING_HOME")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace.to_path_buf());
    forge_home_in(&base)
}

fn forge_home_in(base: &Path) -> PathBuf {
    base.join(".fluid-coding").join("forge")
}

/// `OAuthDevice` is declared in the contract but no device flow exists. Reject it explicitly at
/// every entry point that can receive an auth method.
pub(crate) fn ensure_pat(method: ForgeAuthMethod) -> Result<(), PluginError> {
    match method {
        ForgeAuthMethod::Pat => Ok(()),
        ForgeAuthMethod::OAuthDevice => Err(forge_error("oauth_device is not implemented")),
    }
}

/// Constructed once in `AppState`. `RwLock` guards the in-memory metadata; disk writes are small
/// and atomic so a restart reloads the same accounts without ever reading a token into a response.
pub(crate) struct ForgeService {
    home: PathBuf,
    client: Client,
    accounts: RwLock<BTreeMap<String, StoredAccount>>,
    github: Option<github_device::GitHubOAuth>,
    devices: github_device::DeviceFlows,
    gitlab: Option<gitlab_device::GitLabOAuth>,
    gitlab_devices: gitlab_device::GitLabDeviceFlows,
}

impl fmt::Debug for ForgeService {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ForgeService")
            .field("home", &self.home)
            .finish_non_exhaustive()
    }
}

impl ForgeService {
    /// Bundled client ids work with no setup. An explicit variable overrides them, which is how a
    /// self-managed GitLab instance or a private OAuth app can still be used.
    pub(crate) fn new(home: PathBuf) -> Self {
        let github = env_or_bundled("FLUID_GITHUB_CLIENT_ID", client_ids::GITHUB_CLIENT_ID).map(
            |client_id| github_device::GitHubOAuth {
                client_id,
                device_base: github_device::DEFAULT_DEVICE_BASE.into(),
                api_base: None,
            },
        );
        let gitlab = env_or_bundled("FLUID_GITLAB_CLIENT_ID", client_ids::GITLAB_CLIENT_ID).map(
            |client_id| {
                let instance_base = std::env::var("FLUID_GITLAB_URL")
                    .unwrap_or_else(|_| client_ids::GITLAB_BASE_URL.into())
                    .trim_end_matches('/')
                    .to_string();
                gitlab_device::GitLabOAuth {
                    client_id,
                    api_base: format!("{instance_base}/api/v4"),
                    instance_base,
                }
            },
        );
        Self::with_oauth(home, github, gitlab)
    }

    #[cfg(test)]
    pub(crate) fn with_github(home: PathBuf, github: Option<github_device::GitHubOAuth>) -> Self {
        Self::with_oauth(home, github, None)
    }

    pub(crate) fn with_oauth(
        home: PathBuf,
        github: Option<github_device::GitHubOAuth>,
        gitlab: Option<gitlab_device::GitLabOAuth>,
    ) -> Self {
        // GitHub rejects API calls without a User-Agent, including the device-flow account read.
        // One client default covers every forge request; the value identifies the app, not a user.
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static(concat!("fluid-coding/", env!("CARGO_PKG_VERSION"))),
        );
        let client = Client::builder()
            .default_headers(headers)
            .no_proxy()
            .pool_max_idle_per_host(0)
            .timeout(Duration::from_secs(20))
            .build()
            .expect("rustls HTTP client is always constructible");
        let accounts = load_accounts(&home);
        Self {
            home,
            client,
            accounts: RwLock::new(accounts),
            github,
            devices: github_device::DeviceFlows::default(),
            gitlab,
            gitlab_devices: gitlab_device::GitLabDeviceFlows::default(),
        }
    }

    async fn account(&self, id: &str) -> Result<StoredAccount, PluginError> {
        check_account_id(id)?;
        self.accounts
            .read()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| forge_error(UNKNOWN_ACCOUNT))
    }

    async fn list_reviews(
        &self,
        account: &StoredAccount,
        state: Option<ForgeReviewState>,
    ) -> Result<Vec<ForgeReviewSummary>, PluginError> {
        let mut reviews = match account.public.kind {
            ForgeKind::GitHub => github::list_reviews(&self.client, account).await?,
            ForgeKind::GitLab => gitlab::list_reviews(&self.client, account).await?,
        };
        if let Some(state) = state {
            reviews.retain(|review| review.state == state);
        }
        reviews.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(reviews)
    }

    /// Target branch of an open PR/MR whose source branch matches the current local branch.
    /// Several connected accounts are checked because the app has no account-per-repo binding;
    /// failures are warnings and never block the analysis. Deterministic when two reviews match.
    pub(crate) async fn open_review_target(&self, branch: &str) -> Option<String> {
        let accounts: Vec<StoredAccount> = self.accounts.read().await.values().cloned().collect();
        let mut matches = Vec::new();
        for account in accounts {
            match self
                .list_reviews(&account, Some(ForgeReviewState::Open))
                .await
            {
                Ok(reviews) => {
                    if let Some(target) = review_target_for_branch(&reviews, branch) {
                        matches.push(target);
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "forge: cannot list open reviews for baseline")
                }
            }
        }
        matches.sort();
        matches.dedup();
        matches.into_iter().next()
    }

    async fn get_review(
        &self,
        account: &StoredAccount,
        id: &str,
    ) -> Result<ForgeReviewDetail, PluginError> {
        let (project, number) = parse_review_id(account.public.kind, id)?;
        let detail = match account.public.kind {
            ForgeKind::GitHub => {
                github::get_review(&self.client, account, &project, number).await?
            }
            ForgeKind::GitLab => {
                gitlab::get_review(&self.client, account, &project, number).await?
            }
        };
        if detail.summary.id != id {
            return Err(forge_error(UNKNOWN_REVIEW));
        }
        Ok(detail)
    }
}

impl ForgePort for ForgeService {
    fn manifest(&self) -> PluginManifest {
        forge_manifest(ForgeKind::GitHub)
    }

    fn fetch<'a>(
        &'a self,
        request: &'a ForgeRequest,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<ForgeResponse, PluginError>> + Send + 'a>,
    > {
        Box::pin(async move {
            match request {
                ForgeRequest::ListAccounts => {
                    let accounts = self
                        .accounts
                        .read()
                        .await
                        .values()
                        .map(|entry| entry.public.clone())
                        .collect();
                    Ok(ForgeResponse::Accounts(accounts))
                }
                ForgeRequest::AddAccount(input) => self
                    .add_account(input.clone())
                    .await
                    .map(ForgeResponse::Account),
                ForgeRequest::RemoveAccount { id } => {
                    self.remove_account(id).await?;
                    Ok(ForgeResponse::Removed { id: id.clone() })
                }
                ForgeRequest::ListReviews { account_id, state } => {
                    let account = self.account(account_id).await?;
                    self.list_reviews(&account, *state)
                        .await
                        .map(ForgeResponse::Reviews)
                }
                ForgeRequest::GetReview { account_id, id } => {
                    let account = self.account(account_id).await?;
                    self.get_review(&account, id)
                        .await
                        .map(ForgeResponse::Review)
                }
            }
        })
    }
}
