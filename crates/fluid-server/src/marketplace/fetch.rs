//! HTTP reads for the marketplace: the catalog and plugin manifests. Every read is bounded in time and
//! size, and every failure carries a typed code and a message that never includes the full URL
//! (a catalog URL may carry a query string).

use std::time::Duration;

use fluid_core::{MarketplaceError, MarketplaceErrorCode, PluginCatalog, parse_plugin_catalog};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REDIRECTS: usize = 3;
/// A catalog lists plugins with one-line descriptions: half a megabyte is generous.
pub(super) const MAX_CATALOG_BYTES: usize = 512 * 1024;

/// Fetches and parses the catalog at `url`.
pub(super) async fn fetch_catalog(url: &str) -> Result<PluginCatalog, MarketplaceError> {
    let bytes = fetch_bytes(
        url,
        MAX_CATALOG_BYTES,
        MarketplaceErrorCode::CatalogUnavailable,
    )
    .await?;
    let text = String::from_utf8(bytes).map_err(|_| {
        MarketplaceError::new(
            MarketplaceErrorCode::InvalidCatalog,
            "catalog is not UTF-8 text",
        )
    })?;
    parse_plugin_catalog(&text)
}

/// Fetches `url` as bytes, refusing anything over `limit`. `failure` is the code a transport error,
/// a non-success status or an oversize body reports: the catalog and a plugin fail differently.
pub(super) async fn fetch_bytes(
    url: &str,
    limit: usize,
    failure: MarketplaceErrorCode,
) -> Result<Vec<u8>, MarketplaceError> {
    let fail = |reason: String| MarketplaceError::new(failure, reason);
    let client = reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS))
        .build()
        .map_err(|error| fail(format!("HTTP client unavailable: {}", error.without_url())))?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|error| fail(format!("request failed: {}", error.without_url())))?;
    if !response.status().is_success() {
        return Err(fail(format!("the server answered {}", response.status())));
    }
    if response
        .content_length()
        .is_some_and(|length| length > limit as u64)
    {
        return Err(fail(format!("the response is larger than {limit} bytes")));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| fail(format!("reading failed: {}", error.without_url())))?
    {
        if body.len() + chunk.len() > limit {
            return Err(fail(format!("the response is larger than {limit} bytes")));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
