use std::fmt;

/// Validation failures for the local project model. Pure: no I/O and no environment access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectError {
    Blank(&'static str),
    InvalidId(&'static str),
    InvalidRepoKey(String),
    InvalidPath { field: &'static str, value: String },
    DuplicateRepoKey(String),
    DuplicateRepoPath(String),
    MissingRepoPath(String),
    MissingRemoteUrl(String),
    InvalidRemoteUrl(String),
    InvalidPharoConfig,
    UnknownRepo(String),
    InvalidKey(String),
    InvalidRelation(String),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blank(field) => write!(formatter, "{field} must not be blank"),
            Self::InvalidId(field) => {
                write!(
                    formatter,
                    "{field} must be 1-128 letters, digits, `.`, `_`, `:` or `-`"
                )
            }
            Self::InvalidRepoKey(key) => {
                write!(
                    formatter,
                    "invalid repoKey `{key}`; expected lowercase 1-64 letters, digits, `.`, `_` or `-`"
                )
            }
            Self::InvalidPath { field, value } => {
                write!(
                    formatter,
                    "{field} `{value}` must be relative and must not contain `..`"
                )
            }
            Self::DuplicateRepoKey(key) => write!(formatter, "duplicate repoKey `{key}`"),
            Self::DuplicateRepoPath(path) => write!(formatter, "duplicate repo path `{path}`"),
            Self::MissingRepoPath(key) => {
                write!(
                    formatter,
                    "repo `{key}` needs a local path for a local project"
                )
            }
            Self::MissingRemoteUrl(key) => {
                write!(
                    formatter,
                    "repo `{key}` needs a remote URL for a pharo project"
                )
            }
            Self::InvalidRemoteUrl(url) => write!(formatter, "invalid repo URL `{url}`"),
            Self::InvalidPharoConfig => {
                write!(
                    formatter,
                    "invalid pharo config: expected a PLexus command and project"
                )
            }
            Self::UnknownRepo(key) => write!(formatter, "unknown repoKey `{key}`"),
            Self::InvalidKey(key) => write!(formatter, "invalid namespaced entity key `{key}`"),
            Self::InvalidRelation(message) => {
                write!(formatter, "invalid project relation: {message}")
            }
        }
    }
}

impl std::error::Error for ProjectError {}
