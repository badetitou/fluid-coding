//! Typed forge seam: connected GitHub/GitLab accounts and read-only review access.
//!
//! This module owns contracts and pure mappings only. HTTP, token storage and UI live in upper
//! layers; nothing here performs I/O, reads the environment or touches the filesystem.

use super::{
    CURRENT_CONTRACT_VERSION, PluginError, PluginHost, PluginKind, PluginManifest,
    PluginPermission, PluginRuntime,
};
use crate::change::{
    CellChanges, ChangeBrief, CheckResult, CheckStatus, FileChange, FileStatus, SymbolChanges,
    TagChanges, assess_risk,
};
use serde::{Deserialize, Serialize, Serializer, ser::SerializeStruct};
use std::{fmt, future::Future, pin::Pin};

#[cfg(test)]
#[path = "forge_tests.rs"]
mod forge_tests;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ForgeKind {
    #[default]
    #[serde(rename = "github")]
    GitHub,
    #[serde(rename = "gitlab")]
    GitLab,
}

/// `Pat` is the only implemented auth method. `OAuthDevice` is a declared future capability:
/// no adapter may offer it until an explicit device-flow implementation exists.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ForgeAuthMethod {
    #[default]
    Pat,
    #[serde(rename = "oauth_device")]
    OAuthDevice,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ForgeReviewState {
    Open,
    Merged,
    Closed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ForgeFileStatus {
    Added,
    Modified,
    Removed,
    Renamed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ForgeCheckStatus {
    Passed,
    Failed,
    Pending,
    Unknown,
}

/// A connected account. Secrets live in the server-side secret store, never in this type or in any
/// `ForgeResponse`; this type is safe to log and to send to the web layer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForgeAccount {
    pub id: String,
    pub kind: ForgeKind,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    pub username: String,
    pub auth_method: ForgeAuthMethod,
    #[serde(default)]
    pub scopes: Vec<String>,
}

/// Token-bearing input for adding an account. The token is accepted here only: it is never derived
/// into a response, and `Debug` / serialization keep it out of logs and read paths.
#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForgeAccountInput {
    pub kind: ForgeKind,
    pub label: String,
    #[serde(default)]
    pub base_url: Option<String>,
    pub username: String,
    pub token: String,
    #[serde(default)]
    pub scopes: Vec<String>,
}

impl fmt::Debug for ForgeAccountInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ForgeAccountInput")
            .field("kind", &self.kind)
            .field("label", &self.label)
            .field("base_url", &self.base_url)
            .field("username", &self.username)
            .field("token", &"***")
            .field("scopes", &self.scopes)
            .finish()
    }
}

impl Serialize for ForgeAccountInput {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("ForgeAccountInput", 6)?;
        state.serialize_field("kind", &self.kind)?;
        state.serialize_field("label", &self.label)?;
        state.serialize_field("baseUrl", &self.base_url)?;
        state.serialize_field("username", &self.username)?;
        state.serialize_field("token", &self.token)?;
        state.serialize_field("scopes", &self.scopes)?;
        state.end()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeRequest {
    ListAccounts,
    AddAccount(ForgeAccountInput),
    RemoveAccount {
        id: String,
    },
    ListReviews {
        account_id: String,
        state: Option<ForgeReviewState>,
    },
    GetReview {
        account_id: String,
        id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeResponse {
    Accounts(Vec<ForgeAccount>),
    Account(ForgeAccount),
    Removed { id: String },
    Reviews(Vec<ForgeReviewSummary>),
    Review(ForgeReviewDetail),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForgeReviewSummary {
    pub id: String,
    pub account_id: String,
    pub kind: ForgeKind,
    pub title: String,
    pub author: String,
    pub state: ForgeReviewState,
    pub source_branch: String,
    pub target_branch: String,
    pub url: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForgeFileChange {
    pub path: String,
    pub status: ForgeFileStatus,
    pub additions: u32,
    pub deletions: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForgeCommit {
    pub sha: String,
    pub message: String,
    pub author: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForgeCheck {
    pub name: String,
    pub status: ForgeCheckStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForgeReviewDetail {
    pub summary: ForgeReviewSummary,
    pub body: String,
    #[serde(default)]
    pub files: Vec<ForgeFileChange>,
    #[serde(default)]
    pub commits: Vec<ForgeCommit>,
    #[serde(default)]
    pub checks: Vec<ForgeCheck>,
}

// Serde needs map-shaped variants for an internally tagged enum. The public enums keep their
// newtype variants; these private wire enums carry the documented `kind` tag instead. A newtype
// holding a Vec cannot be internally tagged, and `AddAccount` would collide with the input's own
// `kind` field if it were flattened.
#[derive(Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum ForgeRequestWire {
    ListAccounts,
    AddAccount {
        input: ForgeAccountInput,
    },
    RemoveAccount {
        id: String,
    },
    ListReviews {
        account_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        state: Option<ForgeReviewState>,
    },
    GetReview {
        account_id: String,
        id: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum ForgeResponseWire {
    Accounts { accounts: Vec<ForgeAccount> },
    Account { account: ForgeAccount },
    Removed { id: String },
    Reviews { reviews: Vec<ForgeReviewSummary> },
    Review { review: ForgeReviewDetail },
}

impl Serialize for ForgeRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let wire = match self {
            Self::ListAccounts => ForgeRequestWire::ListAccounts,
            Self::AddAccount(input) => ForgeRequestWire::AddAccount {
                input: input.clone(),
            },
            Self::RemoveAccount { id } => ForgeRequestWire::RemoveAccount { id: id.clone() },
            Self::ListReviews { account_id, state } => ForgeRequestWire::ListReviews {
                account_id: account_id.clone(),
                state: *state,
            },
            Self::GetReview { account_id, id } => ForgeRequestWire::GetReview {
                account_id: account_id.clone(),
                id: id.clone(),
            },
        };
        wire.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ForgeRequest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match ForgeRequestWire::deserialize(deserializer)? {
            ForgeRequestWire::ListAccounts => Self::ListAccounts,
            ForgeRequestWire::AddAccount { input } => Self::AddAccount(input),
            ForgeRequestWire::RemoveAccount { id } => Self::RemoveAccount { id },
            ForgeRequestWire::ListReviews { account_id, state } => {
                Self::ListReviews { account_id, state }
            }
            ForgeRequestWire::GetReview { account_id, id } => Self::GetReview { account_id, id },
        })
    }
}

impl Serialize for ForgeResponse {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let wire = match self {
            Self::Accounts(accounts) => ForgeResponseWire::Accounts {
                accounts: accounts.clone(),
            },
            Self::Account(account) => ForgeResponseWire::Account {
                account: account.clone(),
            },
            Self::Removed { id } => ForgeResponseWire::Removed { id: id.clone() },
            Self::Reviews(reviews) => ForgeResponseWire::Reviews {
                reviews: reviews.clone(),
            },
            Self::Review(review) => ForgeResponseWire::Review {
                review: review.clone(),
            },
        };
        wire.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ForgeResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match ForgeResponseWire::deserialize(deserializer)? {
            ForgeResponseWire::Accounts { accounts } => Self::Accounts(accounts),
            ForgeResponseWire::Account { account } => Self::Account(account),
            ForgeResponseWire::Removed { id } => Self::Removed { id },
            ForgeResponseWire::Reviews { reviews } => Self::Reviews(reviews),
            ForgeResponseWire::Review { review } => Self::Review(review),
        })
    }
}

/// One port for GitHub and GitLab adapters (HTTP adapters live in upper layers). The object-safe
/// boxed future keeps `dyn ForgePort` usable without `async-trait`.
pub trait ForgePort: Send + Sync {
    fn manifest(&self) -> PluginManifest;

    fn fetch<'a>(
        &'a self,
        request: &'a ForgeRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ForgeResponse, PluginError>> + Send + 'a>>;
}

fn kind_slug(kind: ForgeKind) -> &'static str {
    match kind {
        ForgeKind::GitHub => "github",
        ForgeKind::GitLab => "gitlab",
    }
}

/// Canonical, globally unique review id: `github:owner/repo#8` or `gitlab:group/proj!12`.
pub fn review_id(kind: ForgeKind, project: &str, number: u64) -> String {
    let separator = match kind {
        ForgeKind::GitHub => '#',
        ForgeKind::GitLab => '!',
    };
    format!("{}:{}{}{}", kind_slug(kind), project, separator, number)
}

fn forge_error(message: impl Into<String>) -> PluginError {
    PluginError::new("forge", message)
}

/// Read-only manifest. A plain `github.com` / `gitlab.com` account needs no base URL.
pub fn forge_manifest(kind: ForgeKind) -> PluginManifest {
    PluginManifest {
        id: format!("forge:{}", kind_slug(kind)),
        label: match kind {
            ForgeKind::GitHub => "GitHub".into(),
            ForgeKind::GitLab => "GitLab".into(),
        },
        kind: PluginKind::Forge,
        version: "0.1.0".into(),
        capabilities: vec!["reviews:read".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: String::new(),
        permissions: vec![PluginPermission::NetworkOut, PluginPermission::ForgeRead],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
    }
}

/// Declared-only manifest for the future comment/approve capability. No adapter implements it yet.
pub fn forge_write_manifest(kind: ForgeKind) -> PluginManifest {
    let mut manifest = forge_manifest(kind);
    manifest.id = format!("forge:{}:write", kind_slug(kind));
    manifest.label = format!("{} (write)", manifest.label);
    manifest.capabilities = vec!["reviews:write".into()];
    manifest.permissions = vec![
        PluginPermission::NetworkOut,
        PluginPermission::ForgeRead,
        PluginPermission::ForgeWrite,
    ];
    manifest
}

/// Accept `https` only, except `http://localhost` / `http://127.0.0.1` for self-hosted test setups.
/// A GitHub base URL must name a GitHub Enterprise host; plain `github.com` uses the default.
pub fn validate_base_url(kind: ForgeKind, url: Option<&str>) -> Result<(), PluginError> {
    let Some(raw) = url else {
        return Ok(());
    };
    if raw.is_empty() || raw.trim() != raw || raw.chars().any(char::is_whitespace) {
        return Err(forge_error("baseUrl must be a trimmed absolute URL"));
    }
    let (scheme, rest) = raw
        .split_once("://")
        .ok_or_else(|| forge_error("baseUrl must include an http(s) scheme"))?;
    let secure = match scheme {
        "https" => true,
        "http" => false,
        _ => return Err(forge_error("baseUrl must use http or https")),
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(forge_error("baseUrl must have a host and no credentials"));
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host.is_empty() {
        return Err(forge_error("baseUrl must have a host"));
    }
    if let Some((_, port)) = authority.split_once(':') {
        if port.parse::<u16>().is_err() {
            return Err(forge_error("baseUrl has an invalid port"));
        }
    }
    let local = host == "localhost" || host == "127.0.0.1";
    if !secure && !local {
        return Err(forge_error(
            "baseUrl must use https outside localhost test setups",
        ));
    }
    if kind == ForgeKind::GitHub
        && !local
        && (host == "github.com" || host.ends_with(".github.com"))
    {
        return Err(forge_error(
            "plain github.com uses the default base URL; set a GitHub Enterprise host",
        ));
    }
    Ok(())
}

/// Validate untrusted account input before the adapter stores the token. Errors never echo it.
pub fn validate_account_input(input: &ForgeAccountInput) -> Result<(), PluginError> {
    validate_base_url(input.kind, input.base_url.as_deref())?;
    if input.label.trim().is_empty() {
        return Err(forge_error("label must not be blank"));
    }
    if input.username.trim().is_empty() {
        return Err(forge_error("username must not be blank"));
    }
    if input.token.chars().count() < 8 {
        return Err(forge_error("token must be at least 8 characters"));
    }
    Ok(())
}

/// Map a forge review onto the existing Change Brief vocabulary. Facts only: no body, commit
/// message or reviewer opinion becomes evidence; checks contribute their URL as evidence.
pub fn to_change_brief(detail: &ForgeReviewDetail) -> serde_json::Value {
    let files: Vec<FileChange> = detail
        .files
        .iter()
        .map(|file| FileChange {
            path: file.path.clone(),
            old_path: None,
            status: match file.status {
                ForgeFileStatus::Added => FileStatus::Added,
                ForgeFileStatus::Modified => FileStatus::Modified,
                ForgeFileStatus::Removed => FileStatus::Deleted,
                ForgeFileStatus::Renamed => FileStatus::Renamed,
            },
            additions: file.additions,
            deletions: file.deletions,
            binary: false,
        })
        .collect();
    let checks: Vec<CheckResult> = detail
        .checks
        .iter()
        .map(|check| CheckResult {
            id: check.name.clone(),
            label: check.name.clone(),
            status: match check.status {
                ForgeCheckStatus::Passed => CheckStatus::Pass,
                ForgeCheckStatus::Failed => CheckStatus::Fail,
                ForgeCheckStatus::Pending => CheckStatus::Warn,
                ForgeCheckStatus::Unknown => CheckStatus::Skip,
            },
            message: None,
            evidence: check.url.iter().cloned().collect(),
        })
        .collect();
    let risk = assess_risk(&checks, &[]);
    let brief = ChangeBrief {
        version: 1,
        id: detail.summary.id.clone(),
        base: detail.summary.target_branch.clone(),
        head: Some(detail.summary.source_branch.clone()),
        created_at: detail.summary.updated_at.clone(),
        files,
        symbols: SymbolChanges::default(),
        cells: CellChanges::default(),
        tags: TagChanges::default(),
        checks,
        risk,
        intent: None,
        narrative: None,
    };
    serde_json::to_value(brief).expect("ChangeBrief is always serializable")
}
