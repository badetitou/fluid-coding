//! MCP stdio bridge for fluid-coding (ADR-0031, ADR-0054 decision 5).
//!
//! `fluid-coding mcp --server <url> --run <run-id>` serves one tool, `delegate`, over stdio and
//! forwards each call to the running fluid-server. Stdout is the MCP channel: log to stderr only.

mod config;
mod delegate;
mod error;
mod server;

pub use config::{BridgeConfig, TOKEN_ENV, USAGE};
pub use delegate::{DelegateClient, DelegateFailure};
pub use error::BridgeError;
pub use server::{DelegateArgs, DelegateServer, TOOL_NAME, delegate_tool, parse_args};

use rmcp::{ServiceExt, transport::stdio};

/// Serve the bridge on stdin/stdout until the client closes the connection.
pub async fn serve_stdio(config: BridgeConfig) -> Result<(), BridgeError> {
    let service = DelegateServer::new(DelegateClient::new(&config)?);
    let running = service
        .serve(stdio())
        .await
        .map_err(|e| BridgeError::Transport(e.to_string()))?;
    running
        .waiting()
        .await
        .map_err(|e| BridgeError::Transport(e.to_string()))?;
    Ok(())
}

/// Entry point shared by the binaries. `args` are the arguments after `mcp`; the token comes
/// from [`TOKEN_ENV`]. Must be called from a Tokio runtime and before any window or server bind.
pub async fn run<I, S>(args: I) -> Result<(), BridgeError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let config = BridgeConfig::parse(args, std::env::var(TOKEN_ENV).ok())?;
    serve_stdio(config).await
}

/// Print errors on stderr and return the process exit code.
pub async fn run_cli<I, S>(args: I) -> i32
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    match run(args).await {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("fluid-coding mcp: {error}");
            if matches!(error, BridgeError::Usage { .. }) {
                2
            } else {
                1
            }
        }
    }
}
