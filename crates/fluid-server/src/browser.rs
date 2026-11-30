//! Agent browser state and page loading (ADR-0052). The URL and content rules are pure in
//! `fluid-core`; this module performs the one HTTP fetch and keeps the current page in memory.

use std::time::Duration;

use fluid_core::{
    BrowserError, BrowserPage, ContentKind, build_page, parse_page_url, validate_url,
};
use reqwest::{Client, Url, header::CONTENT_TYPE, redirect::Policy};

use crate::AppState;

/// Total time allowed for one page, connection and body included.
const PAGE_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REDIRECTS: usize = 5;
/// Largest body read; a bigger response is refused, never truncated silently.
pub(crate) const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;

/// Parses and checks `input`, fetches it and makes it the current page. A failed load returns its
/// typed error and leaves the previously open page in place.
pub(crate) async fn open(state: &AppState, input: &str) -> Result<BrowserPage, BrowserError> {
    let url = parse_page_url(input)?;
    let client = page_client(PAGE_TIMEOUT)?;
    let page = fetch(&client, &url).await?;
    *state.inner.browser.write().await = Some(page.clone());
    Ok(page)
}

/// The page the agent browser has open, or `NoPageOpen`.
pub(crate) async fn current(state: &AppState) -> Result<BrowserPage, BrowserError> {
    state
        .inner
        .browser
        .read()
        .await
        .clone()
        .ok_or(BrowserError::NoPageOpen)
}

/// The client used for pages: a total timeout, and every redirect target re-checked with the same
/// host rules as the first URL, so a public page cannot bounce the fetch to the user's network.
pub(crate) fn page_client(timeout: Duration) -> Result<Client, BrowserError> {
    Client::builder()
        .timeout(timeout)
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS {
                attempt.error("too many redirects")
            } else if validate_url(attempt.url()).is_err() {
                attempt.error("redirect target is not allowed")
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|_| BrowserError::LoadFailed("the HTTP client could not start".into()))
}

/// Fetches one URL with `client` and reads it into a page. Callers pick the client; tests use a
/// plain client against a loopback server, which the production host rules would refuse.
pub(crate) async fn fetch(client: &Client, url: &Url) -> Result<BrowserPage, BrowserError> {
    let mut response = client
        .get(url.clone())
        .send()
        .await
        .map_err(map_request_error)?;
    let status = response.status();
    if !status.is_success() {
        return Err(BrowserError::HttpStatus(status.as_u16()));
    }
    let kind = content_kind(
        response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
    )?;
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BODY_BYTES as u64)
    {
        return Err(BrowserError::TooLarge);
    }
    let final_url = response.url().clone();
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(map_request_error)? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(BrowserError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    // Bodies are read as UTF-8; invalid bytes become replacement characters rather than failing.
    Ok(build_page(
        &final_url,
        &String::from_utf8_lossy(&body),
        kind,
    ))
}

/// Only `text/html` and `text/plain` are readable. A missing or other type is refused, not shown
/// as an empty page.
fn content_kind(header: Option<&str>) -> Result<ContentKind, BrowserError> {
    let media = header
        .and_then(|value| value.split(';').next())
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    match media.as_str() {
        "text/html" => Ok(ContentKind::Html),
        "text/plain" => Ok(ContentKind::PlainText),
        "" => Err(BrowserError::UnsupportedContent("(none)".into())),
        other => Err(BrowserError::UnsupportedContent(other.to_string())),
    }
}

/// Maps transport errors to typed variants without echoing the URL or the client's message.
fn map_request_error(error: reqwest::Error) -> BrowserError {
    if error.is_timeout() {
        BrowserError::Timeout
    } else if error.is_redirect() {
        BrowserError::RedirectRefused(
            "a redirect target is not allowed or too many redirects".into(),
        )
    } else {
        BrowserError::LoadFailed("the request could not be completed".into())
    }
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;
