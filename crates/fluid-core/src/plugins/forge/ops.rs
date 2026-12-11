//! Typed inputs, outputs and errors of the operations a Forge plugin can offer (ADR-0064 R4d).
//!
//! Nothing here performs I/O. The kernel hands a plugin the credentials of one account for the
//! duration of one call; a plugin never stores them, and `Debug` keeps the token out of logs.

use std::fmt;

use super::types::ForgeKind;
use crate::plugins::PluginError;

/// What a plugin can be asked to do. A plugin that does not offer one answers
/// `ForgeError::Unsupported`, never a panic and never a silent no-op.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgeOperation {
    ListReviews,
    GetReview,
    OpenReviews,
    CreateReview,
    MergeReview,
    RetargetReview,
    LinkedReviews,
    ListIssues,
    CreateIssue,
    LinkSubIssue,
    CloseIssue,
    DeviceSignIn,
}

impl ForgeOperation {
    pub fn label(self) -> &'static str {
        match self {
            Self::ListReviews => "listing reviews",
            Self::GetReview => "reading a review",
            Self::OpenReviews => "listing open reviews",
            Self::CreateReview => "opening a review",
            Self::MergeReview => "merging a review",
            Self::RetargetReview => "retargeting a review",
            Self::LinkedReviews => "linking reviews to tasks",
            Self::ListIssues => "listing issues",
            Self::CreateIssue => "creating issues",
            Self::LinkSubIssue => "linking sub-issues",
            Self::CloseIssue => "closing issues",
            Self::DeviceSignIn => "device sign-in",
        }
    }
}

/// Why a forge call failed: the plugin does not offer the operation, or the call itself failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeError {
    Unsupported {
        plugin: String,
        operation: ForgeOperation,
    },
    Failed(PluginError),
}

impl ForgeError {
    pub fn unsupported(plugin: impl Into<String>, operation: ForgeOperation) -> Self {
        Self::Unsupported {
            plugin: plugin.into(),
            operation,
        }
    }

    pub fn is_unsupported(&self) -> bool {
        matches!(self, Self::Unsupported { .. })
    }

    /// The message without the plugin prefix, as the routes show it to the web.
    pub fn message(&self) -> String {
        match self {
            Self::Unsupported { plugin, operation } => {
                format!("{plugin} does not support {}", operation.label())
            }
            Self::Failed(error) => error.message.clone(),
        }
    }
}

impl From<PluginError> for ForgeError {
    fn from(error: PluginError) -> Self {
        Self::Failed(error)
    }
}

impl fmt::Display for ForgeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported { .. } => formatter.write_str(&self.message()),
            Self::Failed(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for ForgeError {}

/// One account's credentials, lent to a plugin for one call. Never serialized.
#[derive(Clone, PartialEq, Eq)]
pub struct ForgeCredentials {
    pub account_id: String,
    pub kind: ForgeKind,
    pub base_url: Option<String>,
    pub token: String,
}

impl fmt::Debug for ForgeCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ForgeCredentials")
            .field("account_id", &self.account_id)
            .field("kind", &self.kind)
            .field("base_url", &self.base_url)
            .field("token", &"***")
            .finish()
    }
}

/// A pull/merge request to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewReview {
    pub title: String,
    pub body: String,
    pub head: String,
    pub base: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedReview {
    pub number: u64,
    pub url: String,
}

/// An issue to create.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewIssue {
    pub title: String,
    pub body: String,
    pub labels: Vec<String>,
}

/// The code the user types on the forge, plus the secret the kernel polls with.
#[derive(Clone, PartialEq, Eq)]
pub struct DeviceGrant {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

impl fmt::Debug for DeviceGrant {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DeviceGrant")
            .field("device_code", &"***")
            .field("user_code", &self.user_code)
            .field("verification_uri", &self.verification_uri)
            .field("expires_in", &self.expires_in)
            .field("interval", &self.interval)
            .finish()
    }
}

/// The account a finished device sign-in belongs to. The kernel stores it; the token stays there.
#[derive(Clone, PartialEq, Eq)]
pub struct DeviceIdentity {
    pub label: String,
    pub base_url: Option<String>,
    pub username: String,
    pub scopes: Vec<String>,
    pub token: String,
}

impl fmt::Debug for DeviceIdentity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DeviceIdentity")
            .field("label", &self.label)
            .field("base_url", &self.base_url)
            .field("username", &self.username)
            .field("scopes", &self.scopes)
            .field("token", &"***")
            .finish()
    }
}

/// One poll of a device sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceStep {
    Pending,
    /// The forge asks to poll less often; `None` means "add the default step".
    SlowDown(Option<u64>),
    Denied,
    Expired,
    Authorized(DeviceIdentity),
}
