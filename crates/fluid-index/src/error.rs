//! Typed failures for the filesystem adapter. Everything recoverable is a warning in
//! `WorkspaceData`, never a panic and never an invented entity.

use fluid_core::ProjectError;

#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error("invalid project definition: {0}")]
    InvalidProject(#[from] ProjectError),
}
