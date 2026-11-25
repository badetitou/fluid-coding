//! Server-side forge adapter: connected GitHub/GitLab accounts and read-only review access.
//!
//! `fluid_core` owns the wire contract and pure mappings; this module owns the only token-bearing
//! state in the server. Tokens stay in `<home>/forge/tokens` with mode `0600` on Unix and are never
//! part of a `ForgeAccount`, a `ForgeResponse`, a log line or an error message.

mod github;
mod gitlab;
mod http;

#[cfg(test)]
#[path = "tests/mod.rs"]
pub(crate) mod tests;

use std::{
    collections::BTreeMap,
    fmt, fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

use fluid_core::{
    ForgeAccount, ForgeAccountInput, ForgeAuthMethod, ForgeKind, ForgePort, ForgeRequest,
    ForgeResponse, ForgeReviewDetail, ForgeReviewState, ForgeReviewSummary, PluginError,
    PluginManifest, forge_manifest, to_change_brief, validate_account_input, validate_base_url,
};
use reqwest::Client;
use tokio::sync::RwLock;

pub(crate) use http::parse_review_id;

const ACCOUNTS_FILE: &str = "accounts.json";
const TOKENS_DIR: &str = "tokens";

pub(crate) const UNKNOWN_ACCOUNT: &str = "unknown forge account";
pub(crate) const UNKNOWN_REVIEW: &str = "unknown review";

fn forge_error(message: &str) -> PluginError {
    PluginError::new("forge", message)
}

/// The forge secret store lives with the other local app state, never inside a project repo.
pub(crate) fn forge_home(workspace: &Path) -> PathBuf {
    std::env::var_os("FLUID_CODING_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace.join(".fluid-home"))
        .join("forge")
}

/// `OAuthDevice` is declared in the contract but no device flow exists. Reject it explicitly at
/// every entry point that can receive an auth method.
pub(crate) fn ensure_pat(method: ForgeAuthMethod) -> Result<(), PluginError> {
    match method {
        ForgeAuthMethod::Pat => Ok(()),
        ForgeAuthMethod::OAuthDevice => Err(forge_error("oauth_device is not implemented")),
    }
}

fn valid_account_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn check_account_id(id: &str) -> Result<(), PluginError> {
    if valid_account_id(id) {
        Ok(())
    } else {
        Err(forge_error("invalid account id"))
    }
}

fn token_path(home: &Path, id: &str) -> Result<PathBuf, PluginError> {
    check_account_id(id)?;
    Ok(home.join(TOKENS_DIR).join(format!("{id}.token")))
}

#[derive(Clone)]
struct StoredAccount {
    public: ForgeAccount,
    token: String,
}

impl fmt::Debug for StoredAccount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredAccount")
            .field("public", &self.public)
            .field("token", &"***")
            .finish()
    }
}

/// Constructed once in `AppState`. `RwLock` guards the in-memory metadata; disk writes are small
/// and atomic so a restart reloads the same accounts without ever reading a token into a response.
pub(crate) struct ForgeService {
    home: PathBuf,
    client: Client,
    accounts: RwLock<BTreeMap<String, StoredAccount>>,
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
    pub(crate) fn new(home: PathBuf) -> Self {
        let client = Client::builder()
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
        }
    }

    pub(crate) fn manifests() -> Vec<PluginManifest> {
        vec![
            forge_manifest(ForgeKind::GitHub),
            forge_manifest(ForgeKind::GitLab),
        ]
    }

    /// The same review pipeline consumes local changes and forge reviews. This is the explicit
    /// bridge: it fetches a review through the port and maps facts only, never body text. It is a
    /// seam for the review UI, which is not part of the wire request contract yet.
    #[allow(dead_code)]
    pub(crate) async fn change_brief(
        &self,
        account_id: &str,
        id: &str,
    ) -> Result<serde_json::Value, PluginError> {
        let response = self
            .fetch(&ForgeRequest::GetReview {
                account_id: account_id.to_string(),
                id: id.to_string(),
            })
            .await?;
        match response {
            ForgeResponse::Review(detail) => Ok(to_change_brief(&detail)),
            _ => Err(forge_error("unexpected forge response")),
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

    async fn add_account(&self, input: ForgeAccountInput) -> Result<ForgeAccount, PluginError> {
        // Both checks are server-side: the web client is untrusted, and the second one keeps the
        // error text free of any token even if the first one changes in the core.
        validate_base_url(input.kind, input.base_url.as_deref())?;
        validate_account_input(&input)?;

        let mut accounts = self.accounts.write().await;
        let prefix = match input.kind {
            ForgeKind::GitHub => "acct-gh-",
            ForgeKind::GitLab => "acct-gl-",
        };
        let mut sequence = 1usize;
        loop {
            let id = format!("{prefix}{sequence}");
            if !accounts.contains_key(&id) {
                let public = ForgeAccount {
                    id: id.clone(),
                    kind: input.kind,
                    label: input.label.trim().to_string(),
                    base_url: input.base_url.clone(),
                    username: input.username.trim().to_string(),
                    auth_method: ForgeAuthMethod::Pat,
                    scopes: input.scopes.clone(),
                };
                self.write_token(&id, &input.token)?;
                let mut next = accounts.clone();
                next.insert(
                    id,
                    StoredAccount {
                        public: public.clone(),
                        token: input.token.clone(),
                    },
                );
                if let Err(error) = self.save_accounts(&next) {
                    let _ = fs::remove_file(token_path(&self.home, &public.id)?);
                    return Err(error);
                }
                *accounts = next;
                return Ok(public);
            }
            sequence += 1;
        }
    }

    async fn remove_account(&self, id: &str) -> Result<(), PluginError> {
        check_account_id(id)?;
        let mut accounts = self.accounts.write().await;
        let mut next = accounts.clone();
        if next.remove(id).is_none() {
            return Err(forge_error(UNKNOWN_ACCOUNT));
        }
        self.save_accounts(&next)?;
        match fs::remove_file(token_path(&self.home, id)?) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(forge_error("could not remove forge token")),
        }
        *accounts = next;
        Ok(())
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

    fn write_token(&self, id: &str, token: &str) -> Result<(), PluginError> {
        let directory = self.home.join(TOKENS_DIR);
        fs::create_dir_all(&directory)
            .map_err(|_| forge_error("could not create forge secret store"))?;
        restrict_dir(&directory);
        let path = token_path(&self.home, id)?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&path)
            .map_err(|_| forge_error("could not store forge token"))?;
        // `mode` applies only on creation: fix the permissions of a pre-existing file too.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                .map_err(|_| forge_error("could not secure forge token"))?;
        }
        file.write_all(token.as_bytes())
            .map_err(|_| forge_error("could not store forge token"))
    }

    fn save_accounts(&self, accounts: &BTreeMap<String, StoredAccount>) -> Result<(), PluginError> {
        let values: Vec<&ForgeAccount> = accounts.values().map(|entry| &entry.public).collect();
        let bytes = serde_json::to_vec_pretty(&values)
            .map_err(|_| forge_error("could not serialize forge accounts"))?;
        fs::create_dir_all(&self.home).map_err(|_| forge_error("could not create forge store"))?;
        let temporary = self.home.join(format!("{ACCOUNTS_FILE}.tmp"));
        fs::write(&temporary, &bytes).map_err(|_| forge_error("could not save forge accounts"))?;
        fs::rename(&temporary, self.home.join(ACCOUNTS_FILE))
            .map_err(|_| forge_error("could not save forge accounts"))
    }
}

#[cfg(unix)]
fn restrict_dir(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn restrict_dir(_path: &Path) {}

fn load_accounts(home: &Path) -> BTreeMap<String, StoredAccount> {
    let Some(text) = fs::read_to_string(home.join(ACCOUNTS_FILE)).ok() else {
        return BTreeMap::new();
    };
    let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(&text) else {
        tracing::warn!("ignoring unreadable forge account metadata");
        return BTreeMap::new();
    };
    let mut accounts = BTreeMap::new();
    for value in values {
        // Defence in depth: metadata files must never contain a token field.
        if value.get("token").is_some() {
            continue;
        }
        let Ok(account) = serde_json::from_value::<ForgeAccount>(value) else {
            continue;
        };
        if !valid_account_id(&account.id) || ensure_pat(account.auth_method).is_err() {
            continue;
        }
        let Ok(path) = token_path(home, &account.id) else {
            continue;
        };
        let Ok(token) = fs::read_to_string(path) else {
            continue;
        };
        accounts.insert(
            account.id.clone(),
            StoredAccount {
                public: account,
                token,
            },
        );
    }
    accounts
}

impl ForgePort for ForgeService {
    fn manifest(&self) -> PluginManifest {
        Self::manifests()
            .into_iter()
            .next()
            .expect("both forge manifests are always present")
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
