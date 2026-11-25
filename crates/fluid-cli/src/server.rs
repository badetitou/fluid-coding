use crate::error::AppError;
use std::{
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
};
use tokio::net::TcpListener;

const PORT_TRIES: u16 = 20;

#[derive(Debug)]
pub(crate) struct Bound {
    pub listener: TcpListener,
    pub port: u16,
}

/// Binds 127.0.0.1 only, trying up to `PORT_TRIES` consecutive ports.
pub(crate) async fn bind(start: u16) -> Result<Bound, AppError> {
    if start == 0 {
        return Err(AppError::InvalidPort("0".into()));
    }
    let mut last = None;
    let mut end = start;

    for offset in 0..PORT_TRIES {
        let Some(port) = start.checked_add(offset) else {
            break;
        };
        end = port;
        let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        match TcpListener::bind(address).await {
            Ok(listener) => return Ok(Bound { listener, port }),
            Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
                last = Some(AppError::BindFailed {
                    start,
                    end,
                    source: error,
                });
            }
            Err(error) => {
                return Err(AppError::BindFailed {
                    start,
                    end,
                    source: error,
                });
            }
        }
    }

    Err(last.unwrap_or_else(|| AppError::BindFailed {
        start,
        end,
        source: io::Error::new(io::ErrorKind::AddrInUse, "no port available"),
    }))
}

pub(crate) async fn shutdown_signal() {
    if tokio::signal::ctrl_c().await.is_ok() {
        eprintln!("\nfluid-coding: shutting down");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn binds_loopback_and_falls_back_to_the_next_port() {
        let first = bind(0).await.expect_err("port zero is never bound");
        assert!(matches!(first, AppError::InvalidPort(_)));

        let held = bind(4321).await.expect("first bind");
        assert_eq!(
            held.listener.local_addr().unwrap().ip(),
            Ipv4Addr::LOCALHOST
        );

        let next = bind(4321).await.expect("fallback bind");
        assert!(next.port > held.port);
        assert!(next.port < 4321 + PORT_TRIES);
    }
}
