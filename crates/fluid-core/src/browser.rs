//! Pure rules for the agent browser (ADR-0052): which URLs may be opened, and how a fetched HTML
//! document becomes the visible text an agent reads. No I/O, no runtime, wasm-safe.

use std::net::{Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use url::{Host, Url};

use crate::html_text::{extract_title, visible_text};

/// Longest text kept for one page; longer pages are cut and flagged `text_truncated`.
pub const MAX_TEXT_CHARS: usize = 200_000;

/// Every refusal or failure of the agent browser. `code` is the stable wire identifier.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BrowserError {
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    #[error("unsupported scheme {0}; only http and https are allowed")]
    UnsupportedScheme(String),
    #[error("host {0} is blocked: loopback, private and local network addresses are not readable")]
    BlockedHost(String),
    #[error("no page is open")]
    NoPageOpen,
    #[error("page load failed: {0}")]
    LoadFailed(String),
    #[error("page load timed out")]
    Timeout,
    #[error("server answered HTTP {0}")]
    HttpStatus(u16),
    #[error("unsupported content type {0}; only text/html and text/plain can be read")]
    UnsupportedContent(String),
    #[error("page is larger than the 2 MiB limit")]
    TooLarge,
    #[error("redirect refused: {0}")]
    RedirectRefused(String),
}

impl BrowserError {
    /// Stable identifier for the wire error body and the zod schema.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidUrl(_) => "invalid_url",
            Self::UnsupportedScheme(_) => "unsupported_scheme",
            Self::BlockedHost(_) => "blocked_host",
            Self::NoPageOpen => "no_page",
            Self::LoadFailed(_) => "load_failed",
            Self::Timeout => "timeout",
            Self::HttpStatus(_) => "http_status",
            Self::UnsupportedContent(_) => "unsupported_content",
            Self::TooLarge => "too_large",
            Self::RedirectRefused(_) => "redirect_refused",
        }
    }
}

/// The page the agent browser holds: the final URL after redirects and its readable content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserPage {
    pub url: String,
    pub title: Option<String>,
    pub text: String,
    pub text_truncated: bool,
}

/// Parses user or agent input into a URL the browser may open. A bare host such as `example.com`
/// is read as `https://example.com`; any input with a scheme is parsed as written.
pub fn parse_page_url(input: &str) -> Result<Url, BrowserError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(BrowserError::InvalidUrl("the address is empty".into()));
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let url =
        Url::parse(&candidate).map_err(|error| BrowserError::InvalidUrl(error.to_string()))?;
    validate_url(&url)?;
    Ok(url)
}

/// Scheme, credentials and host rules, applied to the first URL and to every redirect target.
pub fn validate_url(url: &Url) -> Result<(), BrowserError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(BrowserError::UnsupportedScheme(url.scheme().to_string()));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(BrowserError::InvalidUrl(
            "credentials in the address are not allowed".into(),
        ));
    }
    match url.host() {
        None => Err(BrowserError::InvalidUrl("the address has no host".into())),
        Some(host) => check_host(&host),
    }
}

fn check_host(host: &Host<&str>) -> Result<(), BrowserError> {
    let blocked = || BrowserError::BlockedHost(host.to_string());
    match host {
        Host::Domain(name) => {
            let name = name.to_ascii_lowercase();
            // A public site always has a dot; single-label names can resolve through search domains.
            if !name.contains('.') || name == "localhost" || name.ends_with(".localhost") {
                return Err(blocked());
            }
            Ok(())
        }
        Host::Ipv4(address) => {
            if ipv4_is_local(*address) {
                Err(blocked())
            } else {
                Ok(())
            }
        }
        Host::Ipv6(address) => {
            let mapped = address.to_ipv4_mapped();
            if ipv6_is_local(*address) || mapped.is_some_and(ipv4_is_local) {
                Err(blocked())
            } else {
                Ok(())
            }
        }
    }
}

fn ipv4_is_local(address: Ipv4Addr) -> bool {
    address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || address.is_unspecified()
        || address.is_broadcast()
        || address.is_multicast()
}

fn ipv6_is_local(address: Ipv6Addr) -> bool {
    let first = address.segments()[0];
    address.is_loopback()
        || address.is_unspecified()
        || address.is_multicast()
        || first & 0xfe00 == 0xfc00 // unique local fc00::/7
        || first & 0xffc0 == 0xfe80 // link local fe80::/10
}

/// How a fetched body is read: HTML is stripped to visible text, plain text is kept as words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentKind {
    Html,
    PlainText,
}

/// Builds the page an agent reads from a fetched body.
pub fn build_page(url: &Url, body: &str, kind: ContentKind) -> BrowserPage {
    let (title, text) = match kind {
        ContentKind::Html => (extract_title(body), visible_text(body)),
        ContentKind::PlainText => (None, body.split_whitespace().collect::<Vec<_>>().join(" ")),
    };
    let truncated = text.chars().count() > MAX_TEXT_CHARS;
    BrowserPage {
        url: url.to_string(),
        title,
        text: text.chars().take(MAX_TEXT_CHARS).collect(),
        text_truncated: truncated,
    }
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;
