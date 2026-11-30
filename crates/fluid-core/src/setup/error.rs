//! Typed setup failures. Pure: no I/O and no environment access.

use std::fmt;

use crate::ProjectError;

/// Every failure a setup caller can surface, including untrusted input and denied capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupError {
    Blank(&'static str),
    InvalidPath { field: &'static str, value: String },
    Project(ProjectError),
    UnknownPlugin(String),
    UnknownPermission(String),
    PermissionDenied(Vec<String>),
    MissingTool(&'static str),
    Io(String),
}

impl From<ProjectError> for SetupError {
    fn from(error: ProjectError) -> Self {
        Self::Project(error)
    }
}

impl fmt::Display for SetupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blank(field) => write!(formatter, "{field} must not be blank"),
            Self::InvalidPath { field, value } => {
                write!(formatter, "{field} `{value}` is not a safe local path")
            }
            Self::Project(error) => write!(formatter, "{error}"),
            Self::UnknownPlugin(id) => write!(formatter, "unknown plugin `{id}`"),
            Self::UnknownPermission(permission) => {
                write!(
                    formatter,
                    "permission `{permission}` is not declared by an enabled plugin"
                )
            }
            Self::PermissionDenied(permissions) => write!(
                formatter,
                "allow these permissions before applying: {}",
                permissions.join(", ")
            ),
            Self::MissingTool(tool) => {
                write!(formatter, "required tool `{tool}` is not installed")
            }
            Self::Io(message) => write!(formatter, "setup I/O error: {message}"),
        }
    }
}

impl std::error::Error for SetupError {}
