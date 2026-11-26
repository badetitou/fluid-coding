//! Origin and Host policy for the local API (ADR-0030).
//!
//! The policy is a pure value (`Policy`) built from a port and a list of dev origins. The only
//! environment read lives in `Policy::from_env`. The axum middleware and the CORS layer both
//! delegate to it, so a foreign page can neither read nor mutate through the browser.

use std::sync::{Arc, OnceLock};

use axum::{
    extract::{Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tracing::warn;

pub(crate) const DEV_ORIGINS_ENV: &str = "FLUID_DEV_ORIGINS";

/// Why a request was refused before routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Denied {
    ForeignHost,
    ForeignOrigin,
}

impl Denied {
    fn message(self) -> &'static str {
        match self {
            Self::ForeignHost => "host not allowed",
            Self::ForeignOrigin => "origin not allowed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Policy {
    origins: Vec<String>,
    hosts: Vec<String>,
}

impl Policy {
    /// `dev_origins` are exact origins such as `http://127.0.0.1:4100`; malformed ones are skipped.
    pub(crate) fn new(port: u16, dev_origins: &[String]) -> Self {
        let mut origins: Vec<String> = ["127.0.0.1", "localhost", "[::1]"]
            .iter()
            .map(|host| format!("http://{host}:{port}"))
            .collect();
        for entry in dev_origins {
            match normalize_origin(entry) {
                Some(origin) => origins.push(origin),
                None => warn!(entry, "ignoring malformed {DEV_ORIGINS_ENV} entry"),
            }
        }
        let hosts = origins
            .iter()
            .filter_map(|origin| origin.split_once("://").map(|(_, host)| host.to_string()))
            .collect();
        Self { origins, hosts }
    }

    pub(crate) fn from_env() -> Self {
        let raw = std::env::var(DEV_ORIGINS_ENV).unwrap_or_default();
        let dev: Vec<String> = raw
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(str::to_string)
            .collect();
        Self::new(crate::telemetry::endpoint_port(), &dev)
    }

    pub(crate) fn origin_allowed(&self, origin: &str) -> bool {
        let origin = origin.to_ascii_lowercase();
        self.origins.contains(&origin)
    }

    fn host_allowed(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        self.hosts.contains(&host)
    }

    /// `origin` is `None` when the header is absent; an unreadable header must be passed as
    /// `Some("null")` so it is treated as foreign.
    pub(crate) fn check(
        &self,
        method: &Method,
        host: Option<&str>,
        origin: Option<&str>,
    ) -> Result<(), Denied> {
        if !host.is_some_and(|host| self.host_allowed(host)) {
            return Err(Denied::ForeignHost);
        }
        let safe = matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS);
        match origin {
            Some(origin) if !safe && !self.origin_allowed(origin) => Err(Denied::ForeignOrigin),
            _ => Ok(()),
        }
    }
}

fn normalize_origin(entry: &str) -> Option<String> {
    let entry = entry.trim().trim_end_matches('/').to_ascii_lowercase();
    let (scheme, authority) = entry.split_once("://")?;
    let valid_authority = !authority.is_empty()
        && !authority.contains(['/', '?', '#', '@', ' '])
        && authority.contains(':');
    ((scheme == "http" || scheme == "https") && valid_authority).then_some(entry)
}

/// The port is only known once the CLI has bound, so the policy is resolved on the first request.
#[derive(Clone)]
pub(crate) struct SharedPolicy(Arc<OnceLock<Policy>>);

impl SharedPolicy {
    pub(crate) fn lazy() -> Self {
        Self(Arc::new(OnceLock::new()))
    }

    #[cfg(test)]
    pub(crate) fn fixed(policy: Policy) -> Self {
        let cell = OnceLock::new();
        let _ = cell.set(policy);
        Self(Arc::new(cell))
    }

    fn get(&self) -> &Policy {
        self.0.get_or_init(Policy::from_env)
    }
}

/// Wraps the whole router, static fallback included: the Host check runs before routing.
pub(crate) fn secure(router: axum::Router, shared: SharedPolicy) -> axum::Router {
    router
        .layer(cors_layer(shared.clone()))
        .layer(axum::middleware::from_fn_with_state(shared, guard))
}

fn cors_layer(shared: SharedPolicy) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
            origin
                .to_str()
                .is_ok_and(|origin| shared.get().origin_allowed(origin))
        }))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::CONTENT_TYPE, header::ACCEPT, header::AUTHORIZATION])
}

async fn guard(State(shared): State<SharedPolicy>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    let origin = headers
        .get(header::ORIGIN)
        .map(|v| v.to_str().unwrap_or("null"));
    match shared.get().check(request.method(), host, origin) {
        Ok(()) => next.run(request).await,
        Err(denied) => {
            warn!(?denied, "refused request by origin policy");
            (StatusCode::FORBIDDEN, denied.message()).into_response()
        }
    }
}
