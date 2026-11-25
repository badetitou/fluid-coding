use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub(crate) enum AppError {
    #[error("{0}\nusage: fluid-coding [--port <n>] [--no-open] [--print-url] [--help]")]
    Usage(String),

    #[error("invalid port `{0}`: expected a number from 1 to 65535")]
    InvalidPort(String),

    #[error("invalid workspace path `{0}`: expected an existing directory")]
    InvalidWorkspace(String),

    #[error("HOME is not set; cannot locate the ~/.cache directory")]
    NoHome,

    #[error("could not bind 127.0.0.1 on ports {start}..={end}: {source}")]
    BindFailed {
        start: u16,
        end: u16,
        #[source]
        source: io::Error,
    },

    #[cfg(target_os = "macos")]
    #[error("could not create native window: {0}")]
    Window(#[from] tao::error::OsError),

    #[cfg(target_os = "macos")]
    #[error("could not create webview: {0}")]
    WebView(#[from] wry::Error),

    #[error(transparent)]
    Join(#[from] tokio::task::JoinError),

    #[error(transparent)]
    Io(#[from] io::Error),

    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
