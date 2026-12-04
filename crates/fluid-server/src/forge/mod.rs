//! Server-side forge kernel (ADR-0064 R4d): connected accounts, their tokens and the pending device
//! sign-ins. GitHub and GitLab are `ForgePort` plugins (`github_plugin`, `gitlab_plugin`); routes
//! reach them only through `select::bind` and `BoundForge`.
//!
//! `fluid_core` owns the wire contract and the trait; this module owns the only token-bearing
//! state in the server. Tokens stay in `<home>/forge/tokens` with mode `0600` on Unix and are never
//! part of a `ForgeAccount`, a `ForgeResponse`, a log line or an error message. A plugin receives
//! one account's credentials for the length of one call.

mod account_store;
mod bound;
mod client_ids;
mod devices;
mod failure;
mod github;
mod github_account;
mod github_checks;
pub(crate) mod github_device;
mod github_linked;
mod github_plugin;
mod github_write;
mod gitlab;
pub(crate) mod gitlab_device;
mod gitlab_plugin;
mod gitlab_write;
mod http;
mod oauth_account;
mod select;

#[cfg(test)]
#[path = "tests/mod.rs"]
pub(crate) mod tests;

use std::{
    collections::BTreeMap,
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use fluid_core::{ForgeAuthMethod, ForgeCredentials, ForgeKind, ForgePort, PluginError};
use reqwest::{
    Client,
    header::{HeaderMap, HeaderValue, USER_AGENT},
};
use tokio::sync::RwLock;

use account_store::{StoredAccount, check_account_id, load_accounts, next_account_id};
pub(crate) use bound::BoundForge;
pub(crate) use devices::{DevicePoll, DeviceStart};
pub(crate) use select::{bind, fetch, resolve_remote};

pub(crate) const UNKNOWN_ACCOUNT: &str = "unknown forge account";
pub(crate) const UNKNOWN_REVIEW: &str = "unknown review";

fn forge_error(message: &str) -> PluginError {
    PluginError::new("forge", message)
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

/// The HTTP client both plugins share. GitHub rejects API calls without a User-Agent, including the
/// device-flow account read; one client default covers every forge request, and the value
/// identifies the app, not a user.
pub(crate) fn http_client() -> Client {
    let mut headers = HeaderMap::new();
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static(concat!("fluid-coding/", env!("CARGO_PKG_VERSION"))),
    );
    Client::builder()
        .default_headers(headers)
        .no_proxy()
        .pool_max_idle_per_host(0)
        .timeout(Duration::from_secs(20))
        .build()
        .expect("rustls HTTP client is always constructible")
}

/// Constructed once in `AppState`. `RwLock` guards the in-memory metadata; disk writes are small
/// and atomic so a restart reloads the same accounts without ever reading a token into a response.
pub(crate) struct ForgeService {
    home: PathBuf,
    accounts: RwLock<BTreeMap<String, StoredAccount>>,
    devices: devices::DeviceFlows,
    /// The built-in plugins, handed to the registry once. Routes never read this field.
    builtin: Vec<Arc<dyn ForgePort>>,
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
        let client = http_client();
        let builtin: Vec<Arc<dyn ForgePort>> = vec![
            Arc::new(github_plugin::GitHubForge::new(client.clone(), github)),
            Arc::new(gitlab_plugin::GitLabForge::new(client, gitlab)),
        ];
        Self {
            accounts: RwLock::new(load_accounts(&home)),
            home,
            devices: devices::DeviceFlows::default(),
            builtin,
        }
    }

    /// The built-in plugins, for the registry to bind.
    pub(crate) fn plugins(&self) -> Vec<Arc<dyn ForgePort>> {
        self.builtin.clone()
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

    pub(crate) async fn has_account(&self, kind: ForgeKind) -> bool {
        self.accounts
            .read()
            .await
            .values()
            .any(|entry| entry.public.kind == kind)
    }

    /// The credentials of one account, lent to a plugin for one call.
    async fn credentials_of(&self, id: &str) -> Result<ForgeCredentials, PluginError> {
        Ok(self.account(id).await?.credentials())
    }

    /// The credentials of the first account of a provider, for repository-level calls.
    async fn credentials_for(&self, kind: ForgeKind) -> Result<ForgeCredentials, PluginError> {
        self.accounts
            .read()
            .await
            .values()
            .find(|entry| entry.public.kind == kind)
            .map(StoredAccount::credentials)
            .ok_or_else(|| forge_error("no matching forge account is connected"))
    }
}
