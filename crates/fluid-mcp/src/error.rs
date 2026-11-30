use thiserror::Error;

/// Failures of the bridge process itself (not tool errors, which go back to the agent).
#[derive(Debug, Error)]
pub enum BridgeError {
    #[error("{message}\n{usage}", usage = crate::config::USAGE)]
    Usage { message: String },
    #[error("could not build the HTTP client: {0}")]
    Http(#[from] reqwest::Error),
    #[error("MCP transport failed: {0}")]
    Transport(String),
}

impl BridgeError {
    pub(crate) fn usage(message: impl Into<String>) -> Self {
        Self::Usage {
            message: message.into(),
        }
    }
}
