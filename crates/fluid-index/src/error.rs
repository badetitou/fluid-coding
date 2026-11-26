//! Typed failures for the filesystem adapter. Everything recoverable is a warning in
//! `WorkspaceData`, never a panic and never an invented entity.

use fluid_core::ProjectError;

#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error("invalid project definition: {0}")]
    InvalidProject(#[from] ProjectError),
    #[error("cannot inspect workspace root `{path}`: {source}")]
    WorkspaceIo {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot inspect repository `{repo}`: {source}")]
    RepoIo {
        repo: String,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot build the analysis baseline: {0}")]
    Baseline(String),
}
