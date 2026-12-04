//! Forge contract types: kinds, accounts and review shapes.

use crate::TaskSource;
use serde::{Deserialize, Serialize, Serializer, ser::SerializeStruct};
use std::fmt;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ForgeKind {
    #[default]
    #[serde(rename = "github")]
    GitHub,
    #[serde(rename = "gitlab")]
    GitLab,
}

impl ForgeKind {
    /// Lowercase name used in plugin ids (`forge:github`) and project settings.
    pub fn slug(self) -> &'static str {
        match self {
            Self::GitHub => "github",
            Self::GitLab => "gitlab",
        }
    }

    /// Prefix of the ids the kernel gives this provider's accounts (`acct-gh-1`).
    pub fn account_prefix(self) -> &'static str {
        match self {
            Self::GitHub => "acct-gh-",
            Self::GitLab => "acct-gl-",
        }
    }

    /// The board source whose tasks this forge's issues become.
    pub fn task_source(self) -> TaskSource {
        match self {
            Self::GitHub => TaskSource::Github,
            Self::GitLab => TaskSource::Gitlab,
        }
    }
}

/// `github` / `gitlab`, the slug in plugin ids, paths and project settings.
impl std::str::FromStr for ForgeKind {
    type Err = ();

    fn from_str(slug: &str) -> Result<Self, ()> {
        match slug {
            "github" => Ok(Self::GitHub),
            "gitlab" => Ok(Self::GitLab),
            _ => Err(()),
        }
    }
}

impl TaskSource {
    /// The forge behind a board source; `None` for local tasks.
    pub fn forge(self) -> Option<ForgeKind> {
        match self {
            Self::Github => Some(ForgeKind::GitHub),
            Self::Gitlab => Some(ForgeKind::GitLab),
            Self::Local => None,
        }
    }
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
    /// A draft PR/MR is work in progress; a ready one is waiting for review.
    #[serde(default)]
    pub draft: bool,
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
