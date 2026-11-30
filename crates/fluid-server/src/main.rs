use fluid_server::demo_app;
use std::{error::Error, net::SocketAddr};
use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // `fluid-server mcp ...` runs the stdio bridge before any logging setup or bind.
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().map(String::as_str) == Some("mcp") {
        std::process::exit(fluid_mcp::run_cli(&argv[1..]).await);
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("fluid_server=info")),
        )
        .init();

    let raw_addr = std::env::var("FLUID_ADDR").unwrap_or_else(|_| "127.0.0.1:4200".into());
    let addr: SocketAddr = raw_addr.parse()?;
    if !addr.ip().is_loopback() {
        return Err(format!("FLUID_ADDR must be loopback, got `{raw_addr}`").into());
    }
    let listener = TcpListener::bind(addr).await?;
    info!(%addr, "fluid-server listening");
    axum::serve(listener, demo_app(addr.port())?)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("shutdown");
}
