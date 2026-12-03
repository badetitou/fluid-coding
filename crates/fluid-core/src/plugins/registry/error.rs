use serde::{Deserialize, Serialize};
use std::fmt;

use super::{PluginError, PluginKind, PluginRuntime};

/// Why the registry refused a manifest. Each variant is one wire `code` (see [`PluginRefusalCode`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginRegistryError {
    /// The manifest failed validation (blank field, duplicate permission, ...).
    Invalid(PluginError),
    /// Another plugin, of any port, already uses this id.
    DuplicateId { id: String },
    /// The port does not load plugins of this runtime (ADR-0064 table).
    RuntimeNotAccepted {
        id: String,
        kind: PluginKind,
        runtime: PluginRuntime,
    },
    /// `bind` named a plugin that was never registered.
    UnknownPlugin { id: String },
    /// The implementation belongs to another port than the manifest's kind.
    HandleMismatch {
        id: String,
        kind: PluginKind,
        handle: PluginKind,
    },
}

impl PluginRegistryError {
    pub fn code(&self) -> PluginRefusalCode {
        match self {
            Self::Invalid(_) => PluginRefusalCode::InvalidManifest,
            Self::DuplicateId { .. } => PluginRefusalCode::DuplicateId,
            Self::RuntimeNotAccepted { .. } => PluginRefusalCode::RuntimeNotAccepted,
            Self::UnknownPlugin { .. } => PluginRefusalCode::UnknownPlugin,
            Self::HandleMismatch { .. } => PluginRefusalCode::HandleMismatch,
        }
    }
}

impl fmt::Display for PluginRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(error) => error.fmt(formatter),
            Self::DuplicateId { id } => {
                write!(formatter, "a plugin with id `{id}` is already registered")
            }
            Self::RuntimeNotAccepted { id, kind, runtime } => write!(
                formatter,
                "{id}: the {kind:?} port does not accept the {runtime:?} runtime"
            ),
            Self::UnknownPlugin { id } => write!(formatter, "no plugin with id `{id}`"),
            Self::HandleMismatch { id, kind, handle } => write!(
                formatter,
                "{id}: a {handle:?} implementation cannot back a {kind:?} plugin"
            ),
        }
    }
}

impl std::error::Error for PluginRegistryError {}

impl From<PluginError> for PluginRegistryError {
    fn from(error: PluginError) -> Self {
        Self::Invalid(error)
    }
}

/// Wire `code` of a refused plugin.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PluginRefusalCode {
    Unreadable,
    InvalidJson,
    InvalidManifest,
    DuplicateId,
    RuntimeNotAccepted,
    UnknownPlugin,
    HandleMismatch,
}

/// A refused plugin: listed to the user, never a panic and never a silent skip.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginRefusal {
    /// Manifest path relative to the workspace root, or `builtin:<id>`.
    pub path: String,
    pub code: PluginRefusalCode,
    pub message: String,
}
