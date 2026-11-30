//! Pure rules for the agent browser (ADR-0052): which URLs may be opened, and how a fetched HTML
//! document becomes the visible text an agent reads. No I/O, no runtime, wasm-safe.

use std::net::{Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use url::{Host, Url};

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

/// Tags whose content is never visible text.
const RAW_TEXT_TAGS: &[&str] = &["script", "style", "noscript", "template", "title"];

/// Tags that start a new line of text.
const BLOCK_TAGS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "br",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "main",
    "nav",
    "ol",
    "option",
    "p",
    "pre",
    "section",
    "table",
    "td",
    "th",
    "tr",
    "ul",
];

/// Visible text of an HTML document: scripts, styles and comments dropped, block tags turned into
/// spaces, entities decoded, whitespace collapsed.
pub fn visible_text(html: &str) -> String {
    // ASCII lowercasing keeps byte offsets identical, so offsets found in `lower` slice `html`.
    let lower = html.to_ascii_lowercase();
    let mut out = String::new();
    let mut pos = 0;
    while pos < html.len() {
        let Some(rel) = lower[pos..].find('<') else {
            push_decoded(&mut out, &html[pos..]);
            break;
        };
        let lt = pos + rel;
        push_decoded(&mut out, &html[pos..lt]);
        // A `<` that does not begin a tag or comment (as in `5 < 6`) is text.
        let starts_markup = lower[lt + 1..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!');
        if !starts_markup {
            out.push('<');
            pos = lt + 1;
            continue;
        }
        if lower[lt..].starts_with("<!--") {
            pos = lower[lt..]
                .find("-->")
                .map_or(html.len(), |end| lt + end + 3);
            continue;
        }
        let gt = lower[lt..].find('>').map_or(html.len(), |end| lt + end + 1);
        let (name, closing) = tag_name(&lower[lt + 1..gt]);
        if !closing && RAW_TEXT_TAGS.contains(&name.as_str()) {
            // Skip to the matching close tag; the loop then consumes that tag like any other.
            let close = format!("</{name}");
            pos = lower[gt..].find(&close).map_or(html.len(), |end| gt + end);
            out.push(' ');
            continue;
        }
        if BLOCK_TAGS.contains(&name.as_str()) {
            out.push(' ');
        }
        pos = gt;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The document title, decoded and collapsed; `None` when absent or blank.
pub fn extract_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title")?;
    let open_end = start + lower[start..].find('>')? + 1;
    let close = open_end + lower[open_end..].find("</title")?;
    let mut title = String::new();
    push_decoded(&mut title, &html[open_end..close]);
    let collapsed = title.split_whitespace().collect::<Vec<_>>().join(" ");
    (!collapsed.is_empty()).then_some(collapsed)
}

/// Name of an open or close tag (lowercase, without the slash) and whether it closes.
fn tag_name(inside: &str) -> (String, bool) {
    let closing = inside.starts_with('/');
    let name: String = inside
        .trim_start_matches('/')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    (name, closing)
}

fn push_decoded(out: &mut String, raw: &str) {
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        // Only the next few bytes can hold an entity; scanning further would make many bare `&`
        // quadratic on a large page. The byte is ASCII, so the slice stays on a char boundary.
        match after.bytes().take(11).position(|byte| byte == b';') {
            Some(end) => match decode_entity(&after[1..end]) {
                Some(decoded) => {
                    out.push(decoded);
                    rest = &after[end + 1..];
                }
                None => {
                    out.push('&');
                    rest = &after[1..];
                }
            },
            None => {
                out.push('&');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
}

fn decode_entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" | "#39" => Some('\''),
        "nbsp" => Some(' '),
        _ => {
            let number = if let Some(hex) = name.strip_prefix("#x").or(name.strip_prefix("#X")) {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                name.strip_prefix('#')?.parse().ok()?
            };
            char::from_u32(number)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn domain_url(text: &str) -> Url {
        Url::parse(text).expect("test url")
    }

    #[test]
    fn bare_host_becomes_https() {
        let url = parse_page_url("  example.com/docs ").expect("valid");
        assert_eq!(url.as_str(), "https://example.com/docs");
    }

    #[test]
    fn empty_and_malformed_input_is_invalid_url() {
        assert!(matches!(
            parse_page_url("   "),
            Err(BrowserError::InvalidUrl(_))
        ));
        assert!(matches!(
            parse_page_url("https://exa mple.com"),
            Err(BrowserError::InvalidUrl(_))
        ));
    }

    #[test]
    fn only_http_and_https_are_allowed() {
        assert_eq!(
            parse_page_url("file:///etc/hosts"),
            Err(BrowserError::UnsupportedScheme("file".into()))
        );
        assert_eq!(
            parse_page_url("javascript://example.com/%0aalert(1)"),
            Err(BrowserError::UnsupportedScheme("javascript".into()))
        );
    }

    #[test]
    fn credentials_are_refused() {
        assert!(matches!(
            parse_page_url("https://user:secret@example.com"),
            Err(BrowserError::InvalidUrl(_))
        ));
    }

    #[test]
    fn local_and_private_hosts_are_blocked() {
        for blocked in [
            "http://localhost:8080/api/tasks",
            "http://app.localhost/",
            "http://intranet/",
            "http://127.0.0.1:7878/",
            "http://10.1.2.3/",
            "http://192.168.0.10/",
            "http://169.254.169.254/latest/meta-data",
            "http://0.0.0.0/",
            "http://[::1]:7878/",
            "http://[fd00::1]/",
            "http://[fe80::1]/",
            "http://[::ffff:127.0.0.1]/",
        ] {
            assert!(
                matches!(parse_page_url(blocked), Err(BrowserError::BlockedHost(_))),
                "{blocked} should be blocked"
            );
        }
    }

    #[test]
    fn public_hosts_are_allowed() {
        for allowed in [
            "https://example.com",
            "http://93.184.216.34/",
            "https://[2606:4700::1111]/",
        ] {
            assert!(
                parse_page_url(allowed).is_ok(),
                "{allowed} should be allowed"
            );
        }
    }

    #[test]
    fn redirect_targets_are_checked_with_the_same_rules() {
        assert!(validate_url(&domain_url("http://127.0.0.1/admin")).is_err());
        assert!(validate_url(&domain_url("https://example.com/next")).is_ok());
    }

    #[test]
    fn visible_text_drops_scripts_styles_and_comments() {
        let html = "<html><head><title>T</title><style>p{color:red}</style></head>\
            <body><!-- hidden --><script>var x = '<p>no</p>';</script>\
            <h1>Hello</h1><p>World &amp; friends</p><noscript>enable js</noscript></body></html>";
        assert_eq!(visible_text(html), "Hello World & friends");
    }

    #[test]
    fn block_tags_separate_words_and_entities_decode() {
        assert_eq!(
            visible_text("<li>one</li><li>two&nbsp;&#x41;&#66;</li>"),
            "one two AB"
        );
        assert_eq!(visible_text("a<br>b"), "a b");
        assert_eq!(
            visible_text("fish &chips; &unknown; 5 & 6"),
            "fish &chips; &unknown; 5 & 6"
        );
    }

    #[test]
    fn unterminated_script_does_not_panic_or_leak() {
        assert_eq!(visible_text("before<script>never closed"), "before");
        assert_eq!(visible_text("tail <"), "tail <");
    }

    #[test]
    fn title_is_decoded_and_optional() {
        assert_eq!(
            extract_title("<title>  Fluid &amp;\n Agent </title>"),
            Some("Fluid & Agent".into())
        );
        assert_eq!(extract_title("<title>   </title>"), None);
        assert_eq!(extract_title("<p>no title</p>"), None);
    }

    #[test]
    fn build_page_flags_truncation() {
        let long = "a".repeat(MAX_TEXT_CHARS + 5);
        let page = build_page(
            &domain_url("https://example.com/"),
            &format!("<p>{long}</p>"),
            ContentKind::Html,
        );
        assert!(page.text_truncated);
        assert_eq!(page.text.chars().count(), MAX_TEXT_CHARS);
        assert_eq!(page.url, "https://example.com/");
    }

    #[test]
    fn plain_text_is_not_parsed_as_markup() {
        let page = build_page(
            &domain_url("https://example.com/notes.txt"),
            "5 < 6\n  and <b>bold</b>",
            ContentKind::PlainText,
        );
        assert_eq!(page.text, "5 < 6 and <b>bold</b>");
        assert_eq!(page.title, None);
    }

    #[test]
    fn lone_angle_bracket_stays_text() {
        assert_eq!(visible_text("5 < 6 and 7 > 2"), "5 < 6 and 7 > 2");
    }

    #[test]
    fn page_wire_shape_matches_the_shared_fixture() {
        const FIXTURE: &str = include_str!("../../../fixtures/contracts/browser-page.json");
        let page = build_page(
            &domain_url("https://example.com/docs"),
            "<html><head><title>Fixture page</title></head><body><h1>Hello</h1><p>world</p></body></html>",
            ContentKind::Html,
        );
        let expected: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
        assert_eq!(serde_json::to_value(&page).expect("serialize"), expected);
    }

    #[test]
    fn error_codes_are_stable() {
        assert_eq!(BrowserError::TooLarge.code(), "too_large");
        assert_eq!(BrowserError::NoPageOpen.code(), "no_page");
        assert_eq!(BrowserError::HttpStatus(404).code(), "http_status");
    }
}
