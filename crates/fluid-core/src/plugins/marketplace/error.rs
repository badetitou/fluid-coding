use serde::{Deserialize, Serialize};
use std::fmt;

/// Why a marketplace action failed. Serialized as the wire `code`; the server maps each one to a
/// status, the web shows the message.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum MarketplaceErrorCode {
    /// The project names no catalog URL in `.fluid/plugins.json`.
    NotConfigured,
    /// The catalog could not be fetched or was not an HTTP success.
    CatalogUnavailable,
    /// The catalog text is not a valid catalog.
    InvalidCatalog,
    /// The requested plugin id is not listed in the catalog.
    NotInCatalog,
    /// The plugin manifest could not be fetched or was not an HTTP success.
    DownloadFailed,
    /// The downloaded bytes do not match the checksum the catalog promised.
    ChecksumMismatch,
    /// The downloaded manifest fails the review-tab manifest rules.
    InvalidManifest,
    /// The manifest's id or version differs from the catalog entry it was installed for.
    ManifestMismatch,
    /// The action needs an installed plugin, and this one is not installed.
    NotInstalled,
    /// A built-in plugin the kernel cannot run without (the Workspace port) cannot be switched off.
    Required,
    /// `.fluid/plugins.json` is not a valid settings file.
    InvalidSettings,
    /// Reading or writing a file under `.fluid/` failed.
    Io,
}

impl MarketplaceErrorCode {
    /// The wire `code` string, for responses that carry it as plain text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotConfigured => "notConfigured",
            Self::CatalogUnavailable => "catalogUnavailable",
            Self::InvalidCatalog => "invalidCatalog",
            Self::NotInCatalog => "notInCatalog",
            Self::DownloadFailed => "downloadFailed",
            Self::ChecksumMismatch => "checksumMismatch",
            Self::InvalidManifest => "invalidManifest",
            Self::ManifestMismatch => "manifestMismatch",
            Self::NotInstalled => "notInstalled",
            Self::Required => "required",
            Self::InvalidSettings => "invalidSettings",
            Self::Io => "io",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketplaceError {
    pub code: MarketplaceErrorCode,
    pub message: String,
}

impl MarketplaceError {
    pub fn new(code: MarketplaceErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for MarketplaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for MarketplaceError {}
