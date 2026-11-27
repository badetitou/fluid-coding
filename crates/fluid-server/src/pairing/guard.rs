//! Device authentication for the LAN listener (ADR-0049).

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

use super::PairingService;

/// `__Host-` forces Secure, Path=/ and no Domain, so a sibling subdomain or insecure origin cannot set it.
pub(crate) const COOKIE: &str = "__Host-fluid_device";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Access {
    Public,
    NeedsDevice,
    Never,
}

/// Static assets are public; the API needs a paired device, except the redeem call itself;
/// the OTLP ingest is for local agents and never reachable from the network.
pub(crate) fn classify(method: &Method, path: &str) -> Access {
    if path.starts_with("/_telemetry") {
        return Access::Never;
    }
    if path == "/api/pair/redeem" {
        return if *method == Method::POST {
            Access::Public
        } else {
            Access::Never
        };
    }
    if path == "/api" || path.starts_with("/api/") {
        return Access::NeedsDevice;
    }
    if matches!(*method, Method::GET | Method::HEAD) {
        Access::Public
    } else {
        Access::Never
    }
}

pub(crate) fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|line| line.split(';'))
        .find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            (key == name).then_some(value)
        })
}

pub(crate) async fn require_device(
    State(service): State<Arc<PairingService>>,
    request: Request,
    next: Next,
) -> Response {
    match classify(request.method(), request.uri().path()) {
        Access::Public => next.run(request).await,
        Access::Never => (StatusCode::FORBIDDEN, "not available over the network").into_response(),
        Access::NeedsDevice => {
            let paired = cookie_value(request.headers(), COOKIE)
                .is_some_and(|secret| service.authenticate(secret));
            if paired {
                next.run(request).await
            } else {
                (StatusCode::UNAUTHORIZED, "device not paired").into_response()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_by_path_and_method() {
        assert_eq!(classify(&Method::GET, "/"), Access::Public);
        assert_eq!(classify(&Method::GET, "/assets/app.js"), Access::Public);
        assert_eq!(classify(&Method::GET, "/pair"), Access::Public);
        assert_eq!(classify(&Method::POST, "/api/pair/redeem"), Access::Public);
        assert_eq!(classify(&Method::GET, "/api/pair/redeem"), Access::Never);
        assert_eq!(classify(&Method::GET, "/api/health"), Access::NeedsDevice);
        assert_eq!(classify(&Method::GET, "/api"), Access::NeedsDevice);
        assert_eq!(
            classify(&Method::POST, "/_telemetry/v1/traces"),
            Access::Never
        );
        assert_eq!(classify(&Method::POST, "/anything"), Access::Never);
    }

    #[test]
    fn finds_the_device_cookie_among_others() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            "a=1; __Host-fluid_device=abc; b=2".parse().unwrap(),
        );
        assert_eq!(cookie_value(&headers, COOKIE), Some("abc"));
        assert_eq!(cookie_value(&headers, "missing"), None);
    }
}
